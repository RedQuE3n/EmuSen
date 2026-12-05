//! One Vulkan compute device and the little of Vulkan a core's shading needs: buffers, compute programs, and submissions waited for,
//! left pending or sent ahead. MarsRT's device, C#'s `GpuDevice.cs` on `ash`, the loader found at run time so a machine without one
//! gets a report and never a link failure. See Hardware/Shared/EmuSen_Gpu.md.

use std::ffi::CStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

use ash::vk;

/// How many shading submissions may be in flight while the host records the next (Mars_Performance.md §42).
pub const AHEAD: usize = 4;

/// How many descriptor sets one recording keeps track of for `Commands::dispatch_again` (EmuSen_Gpu.md §3.1).
pub const WRITTEN_SETS: usize = 16;

/// Names a device by a part of its name, for tests and for a machine with more than one (EmuSen_Gpu.md §4).
pub const DEVICE_VARIABLE: &str = "EMUSEN_GPU_DEVICE";
const PORTABILITY_ENUMERATION: &CStr = c"VK_KHR_portability_enumeration";
const PORTABILITY_SUBSET: &CStr = c"VK_KHR_portability_subset";
const FLOAT_CONTROLS: &CStr = c"VK_KHR_shader_float_controls";

/// Where a buffer's memory lives: the host's, mapped for good, or the device's own, reached only by a copy.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Where {
    Host,
    Device,
}

/// A storage buffer; a host one is mapped for its whole life and read or written through a slice.
pub struct GpuBuffer {
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    bytes: u64,
    mapped: *mut u8,
}

/// A device someone else made and lends, with a queue the borrower alone submits to, so that no lock is shared; the
/// handles are Vulkan's as integers, the loader's entry as Vulkan declares it (EmuSen_Gpu.md §5, EmuSen_DevicePicture.md §5).
#[derive(Clone, Copy)]
pub struct Lent {
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    pub instance: u64,
    pub physical: u64,
    pub device: u64,
    /// The API version the device was made with; 1.2 or later, for timeline semaphores.
    pub api: u32,
    /// The lent queue's family, which has compute, and its index there.
    pub family: u32,
    pub queue: u32,
    /// The family the lender's own queue is of, which a buffer the lender reads must be shared with.
    pub host_family: u32,
    /// Features enabled by the lender (`shader_int64` and `VK_KHR_shader_float_controls`).
    pub int64: bool,
    pub float_controls: bool,
}

impl Lent {
    /// A lend from an ABI that carries the loader's entry as a plain function pointer, as the core ABI does.
    ///
    /// # Safety
    /// `get_instance_proc_addr` is `vkGetInstanceProcAddr` of the loader that made `instance`.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn from_raw(get_instance_proc_addr: unsafe extern "C" fn(), instance: u64, physical: u64, device: u64, api: u32, family: u32, queue: u32, host_family: u32) -> Lent {
        // SAFETY: the caller's; one function pointer for another of the same ABI.
        let get_instance_proc_addr = unsafe { std::mem::transmute::<unsafe extern "C" fn(), vk::PFN_vkGetInstanceProcAddr>(get_instance_proc_addr) };
        Lent { get_instance_proc_addr, instance, physical, device, api, family, queue, host_family, int64: false, float_controls: false }
    }

    /// Sets the lender-enabled device feature flags carried alongside this lend.
    pub fn with_features(mut self, int64: bool, float_controls: bool) -> Self {
        self.int64 = int64;
        self.float_controls = float_controls;
        self
    }
}

/// A timeline semaphore the device made: a value that only grows, signalled by submissions and waited for by others.
pub struct Timeline {
    semaphore: vk::Semaphore,
}

impl Timeline {
    /// Vulkan's handle as an integer, for a host that waits for it on the same device.
    pub fn raw(&self) -> u64 {
        use ash::vk::Handle;
        self.semaphore.as_raw()
    }
}

// SAFETY: the mapped pointer is host memory the device owns for the buffer's life; which thread touches it when is the rasteriser's rule.
unsafe impl Send for GpuBuffer {}
unsafe impl Sync for GpuBuffer {}

impl GpuBuffer {
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Vulkan's handle as an integer, for a host that reads the buffer on the same device (EmuSen_DevicePicture.md §5).
    pub fn raw(&self) -> u64 {
        use ash::vk::Handle;
        self.handle.as_raw()
    }

    /// The mapped bytes as values, for a host buffer.
    ///
    /// # Panics
    /// On a device buffer, which is reached by a copy, not mapped.
    pub fn slice<T: Copy>(&self) -> &[T] {
        assert!(!self.mapped.is_null(), "device memory is reached by a copy, not mapped");
        // SAFETY: mapped for the buffer's life, `bytes` long.
        unsafe { std::slice::from_raw_parts(self.mapped as *const T, self.bytes as usize / size_of::<T>()) }
    }

    #[allow(clippy::mut_from_ref)]
    pub fn slice_mut<T: Copy>(&self) -> &mut [T] {
        assert!(!self.mapped.is_null(), "device memory is reached by a copy, not mapped");
        // SAFETY: as `slice`; the caller has the buffer to itself while it writes.
        unsafe { std::slice::from_raw_parts_mut(self.mapped as *mut T, self.bytes as usize / size_of::<T>()) }
    }
}

/// A compute shader with its storage buffers at bindings 0.. of set 0 and one block of push constants.
pub struct GpuProgram {
    pipeline: vk::Pipeline,
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    /// Plain handles, as the rasteriser's `Drop` copies the program out; the ones past `create_program_with_sets`' count are null.
    sets: [vk::DescriptorSet; AHEAD],
    buffers: usize,
    push_bytes: usize,
}

/// The pending submission's fence and flag, shared with a thread that only waits (the presenter's), which never submits.
pub struct Pending {
    device: ash::Device,
    fence: vk::Fence,
    pending: AtomicBool,
    gone: AtomicBool,
}

impl Pending {
    /// `WaitForPending`: returns once the pending submission has finished; safe from a thread that does not submit, while nothing submits one.
    pub fn wait(&self) {
        if !self.pending.load(Acquire) || self.gone.load(Acquire) {
            return;
        }
        // SAFETY: the fence is the device's own until `gone`.
        unsafe { self.device.wait_for_fences(&[self.fence], true, u64::MAX) }.expect("vkWaitForFences");
        self.pending.store(false, Release);
    }
}

pub struct GpuDevice {
    /// Whether the device and instance are this crate's to destroy; a lent one's are the lender's.
    owned: bool,
    /// The queue's family, and the lender's where the device is lent.
    family: u32,
    host_family: Option<u32>,
    _entry: ash::Entry,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    pending_commands: vk::CommandBuffer,
    fence: vk::Fence,
    pending: Arc<Pending>,
    ahead: Vec<Ahead>,
    memory: vk::PhysicalDeviceMemoryProperties,
    name: String,
    software: bool,
    max_buffer_bytes: u64,
    min_storage_buffer_offset_alignment: u64,
    /// Whether shaders may use 64-bit integers: enabled on a device made here when offered; unknown, so off, on a lent one.
    int64: bool,
    /// Whether shaders may set round-towards-zero and flush denormals for 32-bit floats (VK_KHR_shader_float_controls
    /// enabled, both modes offered), since 1.4; off on a lent device.
    float_controls: bool,
    /// Buffers and programs made here and not yet destroyed, since 1.6.
    live: Tally,
}

/// The count of a device's buffers and programs not yet destroyed, readable after the device is gone, so a test can show
/// a user frees everything it made (EmuSen_Gpu.md §3.4), since 1.6.
#[derive(Clone, Default)]
pub struct Tally(Arc<AtomicUsize>);

impl Tally {
    pub fn count(&self) -> usize {
        self.0.load(Relaxed)
    }
}

struct Candidate {
    physical: vk::PhysicalDevice,
    name: String,
    software: bool,
    family: u32,
    api: u32,
    rank: i32,
}

/// Which submission a recording goes into: one waited for at once, the pending one, or one of the slots ahead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Submission {
    #[default]
    Now,
    Pending,
    Ahead(usize),
}

/// One submission slot that is not waited for when it is made: its commands, its fence, and whether it is still out.
struct Ahead {
    commands: vk::CommandBuffer,
    fence: vk::Fence,
    out: AtomicBool,
}

/// The instance and what it found; it owns the instance until a device takes it over.
struct Enumeration {
    entry: ash::Entry,
    instance: ash::Instance,
    candidates: Vec<Candidate>,
}

/// The first name, in rank order, that contains `wanted` in any case; the first of all when `wanted` is empty.
fn choose<'a>(names: impl IntoIterator<Item = &'a str>, wanted: &str) -> Option<usize> {
    let wanted = wanted.to_lowercase();
    names.into_iter().position(|n| wanted.is_empty() || n.to_lowercase().contains(&wanted))
}

fn has(extensions: &[vk::ExtensionProperties], name: &CStr) -> bool {
    extensions.iter().any(|e| e.extension_name_as_c_str().is_ok_and(|n| n == name))
}

/// The compute-capable devices of an instance in the order this crate chooses them, the loader's order kept among equals.
fn candidates(instance: &ash::Instance) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    let devices = unsafe { instance.enumerate_physical_devices() }.unwrap_or_default();
    for physical in devices {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let queues = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let Some(family) = queues.iter().position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE)) else { continue };
        let rank = match properties.device_type {
            vk::PhysicalDeviceType::DISCRETE_GPU => 0,
            vk::PhysicalDeviceType::INTEGRATED_GPU => 1,
            vk::PhysicalDeviceType::VIRTUAL_GPU => 2,
            _ => 3,
        };
        let name = properties.device_name_as_c_str().map_or_else(|_| "unnamed".to_string(), |n| n.to_string_lossy().into_owned());
        candidates.push(Candidate { physical, name, software: properties.device_type == vk::PhysicalDeviceType::CPU, family: family as u32, api: properties.api_version, rank });
    }
    // A stable sort, where C#'s `List.Sort` is not: equal ranks keep the loader's order.
    candidates.sort_by_key(|c| c.rank);
    candidates
}

/// The device of `instance` this crate would choose: the first named like `EMUSEN_GPU_DEVICE`, else the first by rank;
/// shared with a host that makes a device for a core it does not own (EmuSen_LibretroHost.md §5.3), since 1.5.
pub fn choose_device(instance: &ash::Instance) -> Option<vk::PhysicalDevice> {
    let wanted = std::env::var(DEVICE_VARIABLE).unwrap_or_default();
    let found = candidates(instance);
    choose(found.iter().map(|c| c.name.as_str()), &wanted).map(|i| found[i].physical)
}

impl Enumeration {
    fn new() -> Result<Enumeration, String> {
        // SAFETY: the loader is loaded once and outlives every handle made through it, which the device keeps it for.
        let entry = unsafe { ash::Entry::load() }.map_err(|e| e.to_string())?;
        let application = vk::ApplicationInfo::default().api_version(vk::make_api_version(0, 1, 1, 0));
        let extensions = unsafe { entry.enumerate_instance_extension_properties(None) }.map_err(|e| format!("vkEnumerateInstanceExtensionProperties returned {e}"))?;
        let mut create = vk::InstanceCreateInfo::default().application_info(&application);
        // Without this a loader hides layered devices, which on macOS is every device there is (Mars_Gpu.md §4).
        let names = [PORTABILITY_ENUMERATION.as_ptr()];
        if has(&extensions, PORTABILITY_ENUMERATION) {
            create = create.enabled_extension_names(&names).flags(vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR);
        }
        let instance = unsafe { entry.create_instance(&create, None) }.map_err(|e| format!("vkCreateInstance returned {e}"))?;

        let candidates = candidates(&instance);
        Ok(Enumeration { entry, instance, candidates })
    }
}


impl GpuDevice {
    /// Every compute-capable device the loader offers, in the order it would be chosen; empty with no loader or no driver.
    pub fn device_names() -> Vec<String> {
        match Enumeration::new() {
            Ok(probe) => {
                let names = probe.candidates.iter().map(|c| c.name.clone()).collect();
                unsafe { probe.instance.destroy_instance(None) };
                names
            }
            Err(_) => Vec::new(),
        }
    }

    /// None, with the reason, when there is no usable device: the caller's answer to that is the CPU path.
    pub fn try_create(name_contains: Option<&str>) -> Result<GpuDevice, String> {
        let wanted = name_contains.map(str::to_string).or_else(|| std::env::var(DEVICE_VARIABLE).ok()).unwrap_or_default();
        let probe = match Enumeration::new() {
            Ok(probe) => probe,
            Err(e) => return Err(format!("Vulkan is not available: {e}")),
        };
        let chosen = choose(probe.candidates.iter().map(|c| c.name.as_str()), &wanted);
        let Some(index) = chosen else {
            let report = if probe.candidates.is_empty() { "no Vulkan device offers a compute queue".to_string() } else { format!("no Vulkan device is named like \"{wanted}\"") };
            unsafe { probe.instance.destroy_instance(None) };
            return Err(report);
        };
        let pick = &probe.candidates[index];
        match GpuDevice::open(&probe.entry, &probe.instance, pick) {
            Ok(device) => {
                let _ = pick.api;
                Ok(device)
            }
            Err(e) => {
                unsafe { probe.instance.destroy_instance(None) };
                Err(format!("Vulkan is not available: {e}"))
            }
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// A device the CPU implements (llvmpipe), which runs the same programs slowly.
    pub fn software(&self) -> bool {
        self.software
    }

    /// The most one storage buffer may bind, which a user measures its largest buffer against (Mars_Gpu.md §5).
    pub fn max_buffer_bytes(&self) -> u64 {
        self.max_buffer_bytes
    }

    /// Required byte alignment for storage buffer sub-range offsets.
    pub fn min_storage_buffer_offset_alignment(&self) -> u64 {
        self.min_storage_buffer_offset_alignment
    }

    /// `"{name}, Vulkan {major}.{minor}"`, the report of a device that opened.
    pub fn report(&self) -> String {
        let api = unsafe { self.instance.get_physical_device_properties(self.physical_of()) }.api_version;
        format!("{}, Vulkan {}.{}", self.name, vk::api_version_major(api), vk::api_version_minor(api))
    }

    fn physical_of(&self) -> vk::PhysicalDevice {
        self.physical
    }

    fn open(entry: &ash::Entry, instance: &ash::Instance, pick: &Candidate) -> Result<GpuDevice, String> {
        let priority = [1.0f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default().queue_family_index(pick.family).queue_priorities(&priority)];
        let extensions = unsafe { instance.enumerate_device_extension_properties(pick.physical) }.unwrap_or_default();
        // The float controls' extension, since 1.4, when it is offered with 32-bit round-towards-zero and flush to zero.
        let float_controls = has(&extensions, FLOAT_CONTROLS) && {
            let mut fc = vk::PhysicalDeviceFloatControlsProperties::default();
            let mut p2 = vk::PhysicalDeviceProperties2::default().push_next(&mut fc);
            unsafe { instance.get_physical_device_properties2(pick.physical, &mut p2) };
            fc.shader_rounding_mode_rtz_float32 == vk::TRUE && fc.shader_denorm_flush_to_zero_float32 == vk::TRUE
        };
        let mut names = Vec::with_capacity(2);
        // 64-bit integers in shaders, since 1.3, when the device offers them (EmuSen_Gpu.md §3.2).
        let int64 = unsafe { instance.get_physical_device_features(pick.physical) }.shader_int64 == vk::TRUE;
        let features = vk::PhysicalDeviceFeatures::default().shader_int64(int64);
        let mut device_info = vk::DeviceCreateInfo::default().queue_create_infos(&queue_info).enabled_features(&features);
        // A layered implementation must be told its subset is accepted; this is what MoltenVK over Metal asks (Mars_Gpu.md §4).
        if has(&extensions, PORTABILITY_SUBSET) {
            names.push(PORTABILITY_SUBSET.as_ptr());
        }
        if float_controls {
            names.push(FLOAT_CONTROLS.as_ptr());
        }
        if !names.is_empty() {
            device_info = device_info.enabled_extension_names(&names);
        }
        let device = unsafe { instance.create_device(pick.physical, &device_info, None) }.map_err(|e| format!("vkCreateDevice returned {e}"))?;
        let queue = unsafe { device.get_device_queue(pick.family, 0) };

        let pool_info = vk::CommandPoolCreateInfo::default().queue_family_index(pick.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let pool = unsafe { device.create_command_pool(&pool_info, None) }.map_err(|e| format!("vkCreateCommandPool returned {e}"))?;
        let allocate = vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(2 + AHEAD as u32);
        let buffers = unsafe { device.allocate_command_buffers(&allocate) }.map_err(|e| format!("vkAllocateCommandBuffers returned {e}"))?;
        let fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(|e| format!("vkCreateFence returned {e}"))?;
        let pending_fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(|e| format!("vkCreateFence returned {e}"))?;
        let mut ahead = Vec::with_capacity(AHEAD);
        for slot in 0..AHEAD {
            let fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(|e| format!("vkCreateFence returned {e}"))?;
            ahead.push(Ahead { commands: buffers[2 + slot], fence, out: AtomicBool::new(false) });
        }
        let memory = unsafe { instance.get_physical_device_memory_properties(pick.physical) };
        let properties = unsafe { instance.get_physical_device_properties(pick.physical) };

        Ok(GpuDevice {
            owned: true,
            family: pick.family,
            host_family: None,
            _entry: entry.clone(),
            instance: instance.clone(),
            physical: pick.physical,
            device: device.clone(),
            queue,
            pool,
            commands: buffers[0],
            pending_commands: buffers[1],
            fence,
            pending: Arc::new(Pending { device, fence: pending_fence, pending: AtomicBool::new(false), gone: AtomicBool::new(false) }),
            ahead,
            memory,
            name: pick.name.clone(),
            software: pick.software,
            max_buffer_bytes: properties.limits.max_storage_buffer_range as u64,
            min_storage_buffer_offset_alignment: properties.limits.min_storage_buffer_offset_alignment.max(4),
            int64,
            float_controls,
            live: Tally::default(),
        })
    }

    /// A device someone else made, with the queue it lends; nothing about using it differs from a device made here, and
    /// on drop only what this crate made is destroyed (EmuSen_Gpu.md §5).
    ///
    /// # Safety
    /// The handles are live and of one device, which outlives the `GpuDevice`; the queue is the borrower's alone; the
    /// device was made with the timeline semaphore feature enabled.
    pub unsafe fn lent(lent: &Lent) -> Result<GpuDevice, String> {
        use ash::vk::Handle;
        if vk::api_version_major(lent.api) == 1 && vk::api_version_minor(lent.api) < 2 {
            return Err("a lent device is Vulkan 1.2 or later, for timeline semaphores".to_string());
        }
        // SAFETY: the lender's entry point, of the type Vulkan declares for it; the handles are the caller's promise.
        let entry = unsafe { ash::Entry::from_static_fn(ash::StaticFn { get_instance_proc_addr: lent.get_instance_proc_addr }) };
        let instance = unsafe { ash::Instance::load(entry.static_fn(), vk::Instance::from_raw(lent.instance)) };
        let physical = vk::PhysicalDevice::from_raw(lent.physical);
        let queues = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        match queues.get(lent.family as usize) {
            Some(q) if q.queue_flags.contains(vk::QueueFlags::COMPUTE) && lent.queue < q.queue_count => {}
            _ => return Err("the lent queue is not a compute queue the device has".to_string()),
        }
        let device = unsafe { ash::Device::load(instance.fp_v1_0(), vk::Device::from_raw(lent.device)) };
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let name = properties.device_name_as_c_str().map_or_else(|_| "unnamed".to_string(), |n| n.to_string_lossy().into_owned());
        let queue = unsafe { device.get_device_queue(lent.family, lent.queue) };
        let pool_info = vk::CommandPoolCreateInfo::default().queue_family_index(lent.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let pool = unsafe { device.create_command_pool(&pool_info, None) }.map_err(|e| format!("vkCreateCommandPool returned {e}"))?;
        let allocate = vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(2 + AHEAD as u32);
        let buffers = unsafe { device.allocate_command_buffers(&allocate) }.map_err(|e| format!("vkAllocateCommandBuffers returned {e}"))?;
        let fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(|e| format!("vkCreateFence returned {e}"))?;
        let pending_fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(|e| format!("vkCreateFence returned {e}"))?;
        let mut ahead = Vec::with_capacity(AHEAD);
        for slot in 0..AHEAD {
            let fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(|e| format!("vkCreateFence returned {e}"))?;
            ahead.push(Ahead { commands: buffers[2 + slot], fence, out: AtomicBool::new(false) });
        }
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        Ok(GpuDevice {
            owned: false,
            family: lent.family,
            host_family: Some(lent.host_family),
            _entry: entry,
            instance,
            physical,
            device: device.clone(),
            queue,
            pool,
            commands: buffers[0],
            pending_commands: buffers[1],
            fence,
            pending: Arc::new(Pending { device, fence: pending_fence, pending: AtomicBool::new(false), gone: AtomicBool::new(false) }),
            ahead,
            memory,
            name,
            software: properties.device_type == vk::PhysicalDeviceType::CPU,
            max_buffer_bytes: properties.limits.max_storage_buffer_range as u64,
            min_storage_buffer_offset_alignment: properties.limits.min_storage_buffer_offset_alignment.max(4),
            int64: lent.int64,
            float_controls: lent.float_controls,
            live: Tally::default(),
        })
    }

    /// A handle on the count of this device's buffers and programs not yet destroyed, since 1.6.
    pub fn tally(&self) -> Tally {
        self.live.clone()
    }

    /// Whether shaders may use 64-bit integers (`shaderInt64` enabled), since 1.3.
    pub fn int64(&self) -> bool {
        self.int64
    }

    /// Whether shaders may set 32-bit round-towards-zero and flush to zero (the float controls' extension enabled), since 1.4.
    pub fn float_controls(&self) -> bool {
        self.float_controls
    }

    /// Whether the device is lent, and so may hand its pictures to the lender on the device.
    pub fn is_lent(&self) -> bool {
        !self.owned
    }

    /// A timeline semaphore, starting at zero, on a lent device (whose lender enabled the feature).
    pub fn create_timeline(&self) -> Result<Timeline, String> {
        let mut kind = vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE).initial_value(0);
        let semaphore = unsafe { self.device.create_semaphore(&vk::SemaphoreCreateInfo::default().push_next(&mut kind), None) }.map_err(|e| format!("vkCreateSemaphore returned {e}"))?;
        Ok(Timeline { semaphore })
    }

    /// The value a timeline has reached, waiting for nothing.
    pub fn timeline_value(&self, timeline: &Timeline) -> u64 {
        unsafe { self.device.get_semaphore_counter_value(timeline.semaphore) }.unwrap_or(0)
    }

    pub fn destroy_timeline(&self, timeline: Timeline) {
        unsafe { self.device.destroy_semaphore(timeline.semaphore, None) };
    }

    pub fn pending(&self) -> Arc<Pending> {
        self.pending.clone()
    }

    pub fn wait_for_pending(&self) {
        self.pending.wait();
    }

    pub fn create_buffer(&self, bytes: u64, at: Where) -> Result<GpuBuffer, String> {
        self.create_buffer_for(bytes, at, false)
    }

    /// A buffer in the device's memory that the lender's queue may read as well, for a picture handed on the device.
    pub fn create_buffer_shared(&self, bytes: u64) -> Result<GpuBuffer, String> {
        self.create_buffer_for(bytes, Where::Device, true)
    }

    fn create_buffer_for(&self, bytes: u64, at: Where, shared: bool) -> Result<GpuBuffer, String> {
        let size = bytes.max(4);
        let families = [self.family, self.host_family.unwrap_or(self.family)];
        let mut info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        if shared && families[0] != families[1] {
            info = info.sharing_mode(vk::SharingMode::CONCURRENT).queue_family_indices(&families);
        }
        let handle = unsafe { self.device.create_buffer(&info, None) }.map_err(|e| format!("vkCreateBuffer returned {e}"))?;
        let needs = unsafe { self.device.get_buffer_memory_requirements(handle) };
        let allocate = vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(self.memory_type(needs.memory_type_bits, at)?);
        let memory = match unsafe { self.device.allocate_memory(&allocate, None) } {
            Ok(memory) => memory,
            Err(e) => {
                unsafe { self.device.destroy_buffer(handle, None) };
                return Err(format!("vkAllocateMemory returned {e}"));
            }
        };
        if let Err(e) = unsafe { self.device.bind_buffer_memory(handle, memory, 0) } {
            unsafe {
                self.device.destroy_buffer(handle, None);
                self.device.free_memory(memory, None);
            }
            return Err(format!("vkBindBufferMemory returned {e}"));
        }
        let mapped = if at == Where::Host {
            unsafe { self.device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()) }.map_err(|e| format!("vkMapMemory returned {e}"))? as *mut u8
        } else {
            std::ptr::null_mut()
        };
        self.live.0.fetch_add(1, Relaxed);
        Ok(GpuBuffer { handle, memory, bytes: size, mapped })
    }

    /// Host memory the CPU can read back quickly if there is any, since a readback from write-combined memory crawls.
    fn memory_type(&self, allowed: u32, at: Where) -> Result<u32, String> {
        let need = if at == Where::Host { vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT } else { vk::MemoryPropertyFlags::DEVICE_LOCAL };
        let want = if at == Where::Host { need | vk::MemoryPropertyFlags::HOST_CACHED } else { need };
        for flags in [want, need] {
            for i in 0..self.memory.memory_type_count as usize {
                if allowed & (1 << i) != 0 && self.memory.memory_types[i].property_flags.contains(flags) {
                    return Ok(i as u32);
                }
            }
        }
        Err(format!("no {} memory type suits the buffer", if at == Where::Host { "host" } else { "device" }))
    }

    pub fn destroy_buffer(&self, buffer: GpuBuffer) {
        unsafe {
            if !buffer.mapped.is_null() {
                self.device.unmap_memory(buffer.memory);
            }
            self.device.destroy_buffer(buffer.handle, None);
            self.device.free_memory(buffer.memory, None);
        }
        self.live.0.fetch_sub(1, Relaxed);
    }

    /// A compute shader with its storage buffers at bindings 0..buffers-1 of set 0 and one block of push constants.
    pub fn create_program(&self, spirv: &[u8], buffers: usize, push_bytes: usize) -> Result<GpuProgram, String> {
        self.create_program_with_sets(spirv, buffers, push_bytes, 1)
    }

    /// As `create_program`, with `sets` descriptor sets (at most `AHEAD`), one for each submission that may be out with it at once.
    pub fn create_program_with_sets(&self, spirv: &[u8], buffers: usize, push_bytes: usize, sets: usize) -> Result<GpuProgram, String> {
        self.create_program_specialised(spirv, buffers, push_bytes, sets, &[])
    }

    /// As `create_program_with_sets`, with 32-bit specialisation constants as (constant id, value), since 1.4: one source,
    /// a program for each set of values, the dead branches left out by the driver (EmuSen_Gpu.md §3.3).
    pub fn create_program_specialised(&self, spirv: &[u8], buffers: usize, push_bytes: usize, sets: usize, constants: &[(u32, u32)]) -> Result<GpuProgram, String> {
        if spirv.is_empty() || !spirv.len().is_multiple_of(4) {
            return Err("SPIR-V is a whole number of words".into());
        }
        let words = ash::util::read_spv(&mut std::io::Cursor::new(spirv)).map_err(|e| e.to_string())?;
        let module = unsafe { self.device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None) }.map_err(|e| format!("vkCreateShaderModule returned {e}"))?;

        let bindings: Vec<vk::DescriptorSetLayoutBinding> = (0..buffers as u32)
            .map(|i| vk::DescriptorSetLayoutBinding::default().binding(i).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE))
            .collect();
        let set_layout = unsafe { self.device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings), None) }.map_err(|e| format!("vkCreateDescriptorSetLayout returned {e}"))?;
        let range = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).offset(0).size(push_bytes as u32)];
        let set_layouts = [set_layout];
        let mut layout_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts);
        if push_bytes > 0 {
            layout_info = layout_info.push_constant_ranges(&range);
        }
        let layout = unsafe { self.device.create_pipeline_layout(&layout_info, None) }.map_err(|e| format!("vkCreatePipelineLayout returned {e}"))?;

        let entries: Vec<vk::SpecializationMapEntry> = constants.iter().enumerate().map(|(k, &(id, _))| vk::SpecializationMapEntry { constant_id: id, offset: 4 * k as u32, size: 4 }).collect();
        let data: Vec<u8> = constants.iter().flat_map(|&(_, v)| v.to_le_bytes()).collect();
        let specialisation = vk::SpecializationInfo::default().map_entries(&entries).data(&data);
        let mut stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
        if !constants.is_empty() {
            stage = stage.specialization_info(&specialisation);
        }
        let pipeline_info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout);
        let made = unsafe { self.device.create_compute_pipelines(vk::PipelineCache::null(), &[pipeline_info], None) };
        unsafe { self.device.destroy_shader_module(module, None) };
        let pipeline = match made {
            Ok(pipelines) => pipelines[0],
            Err((_, e)) => return Err(format!("vkCreateComputePipelines returned {e}")),
        };

        let count = sets.clamp(1, AHEAD);
        let sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_BUFFER).descriptor_count((buffers.max(1) * count) as u32)];
        let pool = unsafe { self.device.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(count as u32).pool_sizes(&sizes), None) }.map_err(|e| format!("vkCreateDescriptorPool returned {e}"))?;
        let layouts = vec![set_layout; count];
        let allocated = unsafe { self.device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts)) }.map_err(|e| format!("vkAllocateDescriptorSets returned {e}"))?;
        let mut sets = [vk::DescriptorSet::null(); AHEAD];
        sets[..count].copy_from_slice(&allocated);
        self.live.0.fetch_add(1, Relaxed);
        Ok(GpuProgram { pipeline, layout, set_layout, pool, sets, buffers, push_bytes })
    }

    pub fn destroy_program(&self, program: GpuProgram) {
        unsafe {
            self.device.destroy_pipeline(program.pipeline, None);
            self.device.destroy_pipeline_layout(program.layout, None);
            self.device.destroy_descriptor_pool(program.pool, None);
            self.device.destroy_descriptor_set_layout(program.set_layout, None);
        }
        self.live.0.fetch_sub(1, Relaxed);
    }

    /// `Submit`: records, submits and waits; nothing of this batch is in flight when this returns, though a pending one may be (Mars_Gpu.md §14).
    pub fn submit(&self, record: impl FnOnce(&mut Commands)) {
        self.record(self.commands, self.fence, record);
        unsafe {
            self.device.wait_for_fences(&[self.fence], true, u64::MAX).expect("vkWaitForFences");
            self.device.reset_fences(&[self.fence]).expect("vkResetFences");
        }
    }

    /// `SubmitPending`: records and submits without waiting; one is pending at a time, and the next waits for the last before it records.
    pub fn submit_pending(&self, record: impl FnOnce(&mut Commands)) {
        self.pending.wait();
        unsafe { self.device.reset_fences(&[self.pending.fence]) }.expect("vkResetFences");
        self.record(self.pending_commands, self.pending.fence, record);
        self.pending.pending.store(true, Release);
    }

    /// `SubmitAhead`: records and submits into one of the `AHEAD` slots without waiting, once that slot's last submission has finished (Mars_Performance.md §42).
    pub fn submit_ahead(&self, slot: usize, record: impl FnOnce(&mut Commands)) {
        self.wait_ahead(slot);
        let ahead = &self.ahead[slot];
        self.record(ahead.commands, ahead.fence, record);
        ahead.out.store(true, Relaxed);
    }

    /// Returns once the slot's last submission, if one is out, has finished; the device's thread's alone.
    pub fn wait_ahead(&self, slot: usize) {
        let ahead = &self.ahead[slot];
        if ahead.out.load(Relaxed) {
            unsafe {
                self.device.wait_for_fences(&[ahead.fence], true, u64::MAX).expect("vkWaitForFences");
                self.device.reset_fences(&[ahead.fence]).expect("vkResetFences");
            }
            ahead.out.store(false, Relaxed);
        }
    }

    /// True once the submission has finished, or when it was never made or already waited for; a look that waits for nothing.
    pub fn finished(&self, submission: Submission) -> bool {
        let done = |fence| unsafe { self.device.get_fence_status(fence) }.unwrap_or(true);
        match submission {
            Submission::Now => true,
            Submission::Pending => !self.pending.pending.load(Acquire) || done(self.pending.fence),
            Submission::Ahead(slot) => !self.ahead[slot].out.load(Relaxed) || done(self.ahead[slot].fence),
        }
    }

    /// Every command already ends in a barrier that orders the submissions after it; this adds only the host's (Mars_Gpu.md §14).
    fn record(&self, buffer: vk::CommandBuffer, fence: vk::Fence, record: impl FnOnce(&mut Commands)) {
        unsafe {
            self.device.reset_command_buffer(buffer, vk::CommandBufferResetFlags::empty()).expect("vkResetCommandBuffer");
            self.device.begin_command_buffer(buffer, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).expect("vkBeginCommandBuffer");
        }
        let submission = match self.ahead.iter().position(|a| a.commands == buffer) {
            Some(slot) => Submission::Ahead(slot),
            None if buffer == self.pending_commands => Submission::Pending,
            None => Submission::Now,
        };
        let mut commands = Commands { device: &self.device, commands: buffer, submission, written: [vk::DescriptorSet::null(); WRITTEN_SETS], count: 0, wait: None, signal: None };
        record(&mut commands);
        if !matches!(submission, Submission::Ahead(_)) {
            commands.barrier_to_host();
        }
        let (wait, signal) = (commands.wait, commands.signal);
        unsafe {
            self.device.end_command_buffer(buffer).expect("vkEndCommandBuffer");
            let buffers = [buffer];
            let mut waits = [vk::Semaphore::null(); 1];
            let mut wait_values = [0u64; 1];
            let wait_len = match wait {
                Some((s, v)) => {
                    waits[0] = s;
                    wait_values[0] = v;
                    1
                }
                None => 0,
            };
            let stages = [vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::TRANSFER];
            let mut signals = [vk::Semaphore::null(); 1];
            let mut signal_values = [0u64; 1];
            let signal_len = match signal {
                Some((s, v)) => {
                    signals[0] = s;
                    signal_values[0] = v;
                    1
                }
                None => 0,
            };
            let mut values = vk::TimelineSemaphoreSubmitInfo::default().wait_semaphore_values(&wait_values[..wait_len]).signal_semaphore_values(&signal_values[..signal_len]);
            let mut submit = vk::SubmitInfo::default().command_buffers(&buffers);
            if wait_len > 0 || signal_len > 0 {
                submit = submit.wait_semaphores(&waits[..wait_len]).wait_dst_stage_mask(&stages[..wait_len]).signal_semaphores(&signals[..signal_len]).push_next(&mut values);
            }
            self.device.queue_submit(self.queue, &[submit], fence).expect("vkQueueSubmit");
        }
    }
}

impl Drop for GpuDevice {
    fn drop(&mut self) {
        unsafe {
            if self.owned {
                let _ = self.device.device_wait_idle();
            } else {
                // A lent device's other work is the lender's: only this crate's own submissions are waited for.
                self.pending.wait();
                for slot in 0..self.ahead.len() {
                    self.wait_ahead(slot);
                }
            }
            self.pending.gone.store(true, Release);
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_fence(self.pending.fence, None);
            for ahead in &self.ahead {
                self.device.destroy_fence(ahead.fence, None);
            }
            self.device.destroy_command_pool(self.pool, None);
            if self.owned {
                self.device.destroy_device(None);
                self.instance.destroy_instance(None);
            }
        }
    }
}

/// A picture handed to the host at the end of a submission, in one of two slots: a slot in host memory read back, as
/// every core's picture was, or, on a lent device with the lender's `done` timeline, a slot in the device's memory the
/// lender reads on the device once `ready` reaches the picture's value, written again only once `done` has reached the
/// value of the picture it last held (EmuSen_DevicePicture.md §5.3, §6).
pub struct PictureOut {
    slots: [GpuBuffer; 2],
    ready: Option<Timeline>,
    done: Option<vk::Semaphore>,
    /// The value of the picture each slot last held, and the last value handed; cells, so that a recording that borrows
    /// its owner can hand a picture.
    held: [std::cell::Cell<u64>; 2],
    last: std::cell::Cell<u64>,
    /// The newest value the lender was told of, which alone it must let go of: a picture it never heard of is not waited for.
    told: std::cell::Cell<u64>,
}

/// What `PictureOut::hand` recorded: the slot written, and the value `ready` reaches when it is (0 for a host slot).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handed {
    pub slot: usize,
    pub value: u64,
}

impl PictureOut {
    /// Two slots of `bytes`: on the device when the device is lent and `done` (the lender's timeline, as an integer)
    /// is given, in host memory otherwise.
    pub fn new(gpu: &GpuDevice, bytes: u64, done: Option<u64>) -> Result<PictureOut, String> {
        use ash::vk::Handle;
        let on_device = gpu.is_lent() && done.is_some();
        let make = || if on_device { gpu.create_buffer_shared(bytes) } else { gpu.create_buffer(bytes, Where::Host) };
        let slots = [make()?, make()?];
        let ready = if on_device { Some(gpu.create_timeline()?) } else { None };
        Ok(PictureOut { slots, ready, done: done.filter(|_| on_device).map(vk::Semaphore::from_raw), held: Default::default(), last: Default::default(), told: Default::default() })
    }

    /// Whether pictures are handed on the device.
    pub fn on_device(&self) -> bool {
        self.ready.is_some()
    }

    pub fn slot(&self, i: usize) -> &GpuBuffer {
        &self.slots[i]
    }

    /// The lender told of the picture of `value`, which it will now let go of by `done` before its slot is written again.
    pub fn tell(&self, value: u64) {
        self.told.set(self.told.get().max(value));
    }

    /// The `ready` timeline, on the device.
    pub fn ready(&self) -> Option<&Timeline> {
        self.ready.as_ref()
    }

    /// `bytes` of `picture` copied into slot `i` in this recording, which then waits on the device for the lender to
    /// have let go of what the slot held and signals `ready` with the new picture's value.
    pub fn hand(&self, c: &mut Commands, picture: &GpuBuffer, bytes: u64, i: usize) -> Handed {
        if let (Some(ready), Some(done)) = (&self.ready, self.done) {
            if self.held[i].get() > 0 && self.held[i].get() <= self.told.get() {
                c.wait = Some((done, self.held[i].get()));
            }
            let value = self.last.get() + 1;
            self.last.set(value);
            self.held[i].set(value);
            c.copy(picture, &self.slots[i], bytes, 0, 0);
            c.signal = Some((ready.semaphore, value));
            return Handed { slot: i, value };
        }
        c.copy(picture, &self.slots[i], bytes, 0, 0);
        Handed { slot: i, value: 0 }
    }

    pub fn destroy(self, gpu: &GpuDevice) {
        let [a, b] = self.slots;
        gpu.destroy_buffer(a);
        gpu.destroy_buffer(b);
        if let Some(ready) = self.ready {
            gpu.destroy_timeline(ready);
        }
    }
}

/// What one submission may hold: copies and dispatches, each made to wait for the one before it; and the descriptor sets this
/// recording has written, which `dispatch_again` may bind again.
pub struct Commands<'a> {
    device: &'a ash::Device,
    commands: vk::CommandBuffer,
    submission: Submission,
    written: [vk::DescriptorSet; WRITTEN_SETS],
    count: usize,
    /// A timeline value the submission waits for on the device, and one it signals: a handed picture's (`PictureOut`).
    wait: Option<(vk::Semaphore, u64)>,
    signal: Option<(vk::Semaphore, u64)>,
}

impl Commands<'_> {
    pub fn submission(&self) -> Submission {
        self.submission
    }

    /// The submission waits on the device, before its commands, for a timeline semaphore of this device to reach `value`.
    pub fn wait_for(&mut self, timeline: u64, value: u64) {
        use ash::vk::Handle;
        self.wait = Some((vk::Semaphore::from_raw(timeline), value));
    }

    /// The submission signals a timeline semaphore of this device with `value` once its commands are done.
    pub fn signal(&mut self, timeline: u64, value: u64) {
        use ash::vk::Handle;
        self.signal = Some((vk::Semaphore::from_raw(timeline), value));
    }

    pub fn fill(&mut self, buffer: &GpuBuffer, word: u32) {
        unsafe { self.device.cmd_fill_buffer(self.commands, buffer.handle, 0, vk::WHOLE_SIZE, word) };
        self.barrier();
    }

    /// Copies bytes between buffers without emitting a trailing pipeline barrier.
    pub fn copy_raw(&mut self, from: &GpuBuffer, to: &GpuBuffer, bytes: u64, from_offset: u64, to_offset: u64) {
        let region = [vk::BufferCopy::default().src_offset(from_offset).dst_offset(to_offset).size(if bytes == 0 { from.bytes.min(to.bytes) } else { bytes })];
        unsafe { self.device.cmd_copy_buffer(self.commands, from.handle, to.handle, &region) };
    }

    /// `bytes` zero copies the shorter of the two.
    pub fn copy(&mut self, from: &GpuBuffer, to: &GpuBuffer, bytes: u64, from_offset: u64, to_offset: u64) {
        self.copy_raw(from, to, bytes, from_offset, to_offset);
        self.barrier();
    }

    pub fn dispatch<T: Copy>(&mut self, program: &GpuProgram, buffers: &[&GpuBuffer], push: &T, x: u32, y: u32, z: u32) {
        self.dispatch_in(program, 0, buffers, push, x, y, z);
    }

    /// The descriptor set is written here, at record time, which is sound only because the last submission to use that set has finished.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_in<T: Copy>(&mut self, program: &GpuProgram, set: usize, buffers: &[&GpuBuffer], push: &T, x: u32, y: u32, z: u32) {
        assert!(buffers.len() == program.buffers, "the program binds {} buffers, not {}", program.buffers, buffers.len());
        assert!(size_of::<T>() == program.push_bytes, "the program takes {} bytes of push constants, not {}", program.push_bytes, size_of::<T>());
        const STACK_BUFFERS: usize = 32;
        // SAFETY: the push value is plain data of the program's size, read as bytes.
        let bytes = unsafe { std::slice::from_raw_parts((push as *const T).cast::<u8>(), size_of::<T>()) };
        unsafe {
            if buffers.len() <= STACK_BUFFERS {
                let mut infos = [vk::DescriptorBufferInfo::default(); STACK_BUFFERS];
                for (dst, b) in infos.iter_mut().zip(buffers.iter()) {
                    *dst = vk::DescriptorBufferInfo::default().buffer(b.handle).offset(0).range(vk::WHOLE_SIZE);
                }
                let mut writes = [vk::WriteDescriptorSet::default(); STACK_BUFFERS];
                for (i, dst) in writes[..buffers.len()].iter_mut().enumerate() {
                    *dst = vk::WriteDescriptorSet::default()
                        .dst_set(program.sets[set])
                        .dst_binding(i as u32)
                        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                        .buffer_info(std::slice::from_ref(&infos[i]));
                }
                self.device.update_descriptor_sets(&writes[..buffers.len()], &[]);
            } else {
                let infos: Vec<[vk::DescriptorBufferInfo; 1]> = buffers.iter().map(|b| [vk::DescriptorBufferInfo::default().buffer(b.handle).offset(0).range(vk::WHOLE_SIZE)]).collect();
                let writes: Vec<vk::WriteDescriptorSet> = infos
                    .iter()
                    .enumerate()
                    .map(|(i, info)| vk::WriteDescriptorSet::default().dst_set(program.sets[set]).dst_binding(i as u32).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(info))
                    .collect();
                self.device.update_descriptor_sets(&writes, &[]);
            }
            self.device.cmd_bind_pipeline(self.commands, vk::PipelineBindPoint::COMPUTE, program.pipeline);
            self.device.cmd_bind_descriptor_sets(self.commands, vk::PipelineBindPoint::COMPUTE, program.layout, 0, &[program.sets[set]], &[]);
            if !bytes.is_empty() {
                self.device.cmd_push_constants(self.commands, program.layout, vk::ShaderStageFlags::COMPUTE, 0, bytes);
            }
            self.device.cmd_dispatch(self.commands, x, y, z);
        }
        if self.count < WRITTEN_SETS && !self.written[..self.count].contains(&program.sets[set]) {
            self.written[self.count] = program.sets[set];
            self.count += 1;
        }
        self.barrier();
    }

    /// The program dispatched again in this recording with the buffers `dispatch_in` wrote its set with here, the set bound and
    /// not written: a set written after it was bound would invalidate the recording (EmuSen_Gpu.md §3.1).
    ///
    /// # Panics
    /// When this recording has not written the program's set by `dispatch_in`.
    pub fn dispatch_again<T: Copy>(&mut self, program: &GpuProgram, set: usize, push: &T, x: u32, y: u32, z: u32) {
        assert!(self.written[..self.count].contains(&program.sets[set]), "dispatched again before this recording wrote the program's set {set}");
        assert!(size_of::<T>() == program.push_bytes, "the program takes {} bytes of push constants, not {}", program.push_bytes, size_of::<T>());
        // SAFETY: the push value is plain data of the program's size, read as bytes.
        let bytes = unsafe { std::slice::from_raw_parts((push as *const T).cast::<u8>(), size_of::<T>()) };
        unsafe {
            self.device.cmd_bind_pipeline(self.commands, vk::PipelineBindPoint::COMPUTE, program.pipeline);
            self.device.cmd_bind_descriptor_sets(self.commands, vk::PipelineBindPoint::COMPUTE, program.layout, 0, &[program.sets[set]], &[]);
            if !bytes.is_empty() {
                self.device.cmd_push_constants(self.commands, program.layout, vk::ShaderStageFlags::COMPUTE, 0, bytes);
            }
            self.device.cmd_dispatch(self.commands, x, y, z);
        }
        self.barrier();
    }

    /// Everything after waits for everything before, in this submission and the ones that follow it.
    pub fn barrier(&mut self) {
        let barrier = [vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::TRANSFER_READ | vk::AccessFlags::TRANSFER_WRITE)];
        let stages = vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::TRANSFER;
        unsafe { self.device.cmd_pipeline_barrier(self.commands, stages, stages, vk::DependencyFlags::empty(), &barrier, &[], &[]) };
    }

    /// A fence makes only the device's own accesses complete; a host read of mapped memory needs this as well.
    pub fn barrier_to_host(&mut self) {
        let barrier = [vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::SHADER_WRITE | vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ)];
        unsafe {
            self.device.cmd_pipeline_barrier(
                self.commands,
                vk::PipelineStageFlags::COMPUTE_SHADER | vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &barrier,
                &[],
                &[],
            )
        };
    }
}

#[cfg(test)]
mod tests {
    use super::choose;

    const RANKED: [&str; 3] = ["AMD Radeon RX 6800 (RADV NAVI21)", "AMD Ryzen 7 7700X 8-Core Processor (RADV RAPHAEL_MENDOCINO)", "llvmpipe (LLVM 22.1.8, 256 bits)"];

    #[test]
    fn with_no_name_the_first_by_rank_is_chosen() {
        assert_eq!(choose(RANKED, ""), Some(0));
    }

    #[test]
    fn a_name_is_matched_by_any_part_of_it_in_any_case() {
        assert_eq!(choose(RANKED, "raphael"), Some(1));
        assert_eq!(choose(RANKED, "LLVMPIPE"), Some(2));
        assert_eq!(choose(RANKED, "RADV"), Some(0), "the first by rank of two that match");
    }

    #[test]
    fn a_name_no_device_has_chooses_none() {
        assert_eq!(choose(RANKED, "GeForce"), None);
        assert_eq!(choose([], ""), None);
    }

    #[test]
    fn lent_from_raw_defaults_feature_flags_false_and_with_features_enables_them() {
        unsafe extern "C" fn stub() {}
        let base = unsafe { super::Lent::from_raw(stub, 1, 2, 3, super::vk::API_VERSION_1_2, 0, 0, 0) };
        assert!(!base.int64 && !base.float_controls);
        let featured = base.with_features(true, true);
        assert!(featured.int64 && featured.float_controls);
    }
}
