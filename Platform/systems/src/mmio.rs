//! Unified 8-system declarative MMIO and hardware unit bitfield descriptor tables and decoder.

use crate::debug::{Memory, Unit, find, register, unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegAccess {
    ReadOnly,
    WriteOnly,
    ReadWrite,
}

impl RegAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            RegAccess::ReadOnly => "ro",
            RegAccess::WriteOnly => "wo",
            RegAccess::ReadWrite => "rw",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegBacking {
    /// Reads live architectural value from `Unit` `unit` register `reg`.
    Unit { unit: &'static str, reg: &'static str },
    /// Reads bytes at `offset` in a non-side-effecting memory space.
    Space { space: &'static str, offset: u32, big_endian: bool },
    /// Last-written shadow from bus writes when neither Unit nor safe Space holds it.
    FlowShadow { bus_addr: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Bool { zero: &'static str, one: &'static str },
    Enum(&'static [(u64, &'static str)]),
    Uint { unit: &'static str, scale: u32, bias: i32 },
    HexAddr { shift_left: u8, base: u32 },
}

pub struct MmioFieldDesc {
    pub name: &'static str,
    pub msb: u8,
    pub lsb: u8,
    pub kind: FieldKind,
}

pub struct MmioRegDesc {
    pub group: &'static str,
    pub address: u32,
    pub addr_text: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub bits: u8,
    pub access: RegAccess,
    pub backing: RegBacking,
    pub fields: &'static [MmioFieldDesc],
}

/// One decoded bitfield entry inside a decoded MMIO register.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedMmioField {
    pub name: &'static str,
    pub msb: u8,
    pub lsb: u8,
    pub raw: u64,
    pub text: String,
    pub kind: &'static str,
}

/// One decoded MMIO register with its raw value, backing metadata, and decoded bitfields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedMmioReg {
    pub group: &'static str,
    pub address: u32,
    pub addr_text: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub bits: u8,
    pub access: &'static str,
    pub value: u64,
    pub available: bool,
    pub unit_id: Option<u32>,
    pub unit_name: Option<String>,
    pub unit_reg: Option<String>,
    pub writable: bool,
    pub fields: Vec<DecodedMmioField>,
}

const fn b(name: &'static str, bit: u8, zero: &'static str, one: &'static str) -> MmioFieldDesc {
    MmioFieldDesc { name, msb: bit, lsb: bit, kind: FieldKind::Bool { zero, one } }
}

const fn e(name: &'static str, msb: u8, lsb: u8, table: &'static [(u64, &'static str)]) -> MmioFieldDesc {
    MmioFieldDesc { name, msb, lsb, kind: FieldKind::Enum(table) }
}

const fn u(name: &'static str, msb: u8, lsb: u8, unit_str: &'static str) -> MmioFieldDesc {
    MmioFieldDesc { name, msb, lsb, kind: FieldKind::Uint { unit: unit_str, scale: 1, bias: 0 } }
}

const fn hex_addr(name: &'static str, msb: u8, lsb: u8, shift_left: u8, base: u32) -> MmioFieldDesc {
    MmioFieldDesc { name, msb, lsb, kind: FieldKind::HexAddr { shift_left, base } }
}

// ---- NES / FDS -----------------------------------------------------------------------------------------------------

static NES_NT_ENUM: &[(u64, &str)] = &[(0, "$2000"), (1, "$2400"), (2, "$2800"), (3, "$2C00")];
static NES_PPUCTRL_FIELDS: &[MmioFieldDesc] = &[
    b("NMI Enable", 7, "Off", "On"),
    b("PPU Master/Slave", 6, "EXT Input", "EXT Output"),
    b("Sprite Size", 5, "8x8", "8x16"),
    b("BG Pattern Base", 4, "$0000", "$1000"),
    b("Sprite Pattern Base", 3, "$0000", "$1000"),
    b("VRAM Increment", 2, "+1 (Across)", "+32 (Down)"),
    e("Base Nametable", 1, 0, NES_NT_ENUM),
];
static NES_PPUMASK_FIELDS: &[MmioFieldDesc] = &[
    b("Emphasize Blue", 7, "Off", "On"),
    b("Emphasize Green", 6, "Off", "On"),
    b("Emphasize Red", 5, "Off", "On"),
    b("Show Sprites", 4, "Hide", "Show"),
    b("Show Background", 3, "Hide", "Show"),
    b("Show Sprites Left-8", 2, "Clip", "Show"),
    b("Show BG Left-8", 1, "Clip", "Show"),
    b("Greyscale", 0, "Color", "Greyscale"),
];
static NES_PPUSTATUS_FIELDS: &[MmioFieldDesc] = &[
    b("VBlank", 7, "Clear", "In VBlank"),
    b("Sprite 0 Hit", 6, "Clear", "Hit"),
    b("Sprite Overflow", 5, "Clear", "Overflow"),
];
static NES_LOOPY_FIELDS: &[MmioFieldDesc] = &[
    u("Fine Y", 14, 12, "px"),
    e("Nametable", 11, 10, NES_NT_ENUM),
    u("Coarse Y", 9, 5, "tile"),
    u("Coarse X", 4, 0, "tile"),
];
static NES_SND_CHN_FIELDS: &[MmioFieldDesc] = &[
    b("DMC IRQ", 7, "Clear", "Active"),
    b("Frame IRQ", 6, "Clear", "Active"),
    b("DMC Active", 4, "Off", "On"),
    b("Noise Enable", 3, "Off", "On"),
    b("Triangle Enable", 2, "Off", "On"),
    b("Pulse 2 Enable", 1, "Off", "On"),
    b("Pulse 1 Enable", 0, "Off", "On"),
];
static NES_OAMDMA_FIELDS: &[MmioFieldDesc] = &[hex_addr("Source Page", 7, 0, 8, 0)];
static NES_MAPPER_FIELDS: &[MmioFieldDesc] = &[u("iNES Mapper", 15, 0, "")];

static NES_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "PPU", address: 0x2000, addr_text: "$2000", name: "PPUCTRL", label: "PPU Control", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "PPUCTRL" }, fields: NES_PPUCTRL_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2001, addr_text: "$2001", name: "PPUMASK", label: "PPU Mask", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "PPUMASK" }, fields: NES_PPUMASK_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2002, addr_text: "$2002", name: "PPUSTATUS", label: "PPU Status", bits: 8, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "PPU", reg: "PPUSTATUS" }, fields: NES_PPUSTATUS_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2005, addr_text: "$2005", name: "PPU_V", label: "Loopy v Address Latch", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "v" }, fields: NES_LOOPY_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2006, addr_text: "$2006", name: "PPU_T", label: "Loopy t Temp Latch", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "t" }, fields: NES_LOOPY_FIELDS },
    MmioRegDesc { group: "APU", address: 0x4015, addr_text: "$4015", name: "SND_CHN", label: "APU Status / Channel Enable", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "APU", reg: "Status" }, fields: NES_SND_CHN_FIELDS },
    MmioRegDesc { group: "DMA/Joy", address: 0x4014, addr_text: "$4014", name: "OAMDMA", label: "OAM DMA High Page", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::FlowShadow { bus_addr: 0x4014 }, fields: NES_OAMDMA_FIELDS },
    MmioRegDesc { group: "Mapper", address: 0x8000, addr_text: "Board", name: "MAPPER", label: "Cartridge Board Mapper", bits: 16, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "Board", reg: "Mapper" }, fields: NES_MAPPER_FIELDS },
];

// ---- SNES ----------------------------------------------------------------------------------------------------------

static SNES_BGMODE_ENUM: &[(u64, &str)] = &[
    (0, "Mode 0 (4x 2bpp)"),
    (1, "Mode 1 (4/4/2bpp)"),
    (2, "Mode 2 (Offset-per-tile)"),
    (3, "Mode 3 (8/4bpp)"),
    (4, "Mode 4 (8/2bpp OPT)"),
    (5, "Mode 5 (Hi-res 4/2bpp)"),
    (6, "Mode 6 (Hi-res 4bpp OPT)"),
    (7, "Mode 7 (Affine)"),
];
static SNES_SC_SIZE_ENUM: &[(u64, &str)] = &[(0, "32x32"), (1, "64x32"), (2, "32x64"), (3, "64x64")];
static SNES_OBJ_SIZE_ENUM: &[(u64, &str)] = &[
    (0, "8x8 / 16x16"),
    (1, "8x8 / 32x32"),
    (2, "8x8 / 64x64"),
    (3, "16x16 / 32x32"),
    (4, "16x16 / 64x64"),
    (5, "32x32 / 64x64"),
    (6, "16x32 / 32x64"),
    (7, "16x32 / 32x32"),
];
static SNES_INIDISP_FIELDS: &[MmioFieldDesc] = &[b("Force Blank", 7, "Display On", "Forced Blank"), u("Brightness", 3, 0, "/15")];
static SNES_OBSEL_FIELDS: &[MmioFieldDesc] = &[
    e("Object Size", 7, 5, SNES_OBJ_SIZE_ENUM),
    u("Name Select Gap", 4, 3, "x8KB"),
    hex_addr("Name Base", 2, 0, 14, 0),
];
static SNES_BGMODE_FIELDS: &[MmioFieldDesc] = &[
    b("BG4 Tile Size", 7, "8x8", "16x16"),
    b("BG3 Tile Size", 6, "8x8", "16x16"),
    b("BG2 Tile Size", 5, "8x8", "16x16"),
    b("BG1 Tile Size", 4, "8x8", "16x16"),
    b("BG3 Priority", 3, "Normal", "High"),
    e("BG Mode", 2, 0, SNES_BGMODE_ENUM),
];
static SNES_MOSAIC_FIELDS: &[MmioFieldDesc] = &[
    MmioFieldDesc { name: "Mosaic Size", msb: 7, lsb: 4, kind: FieldKind::Uint { unit: "px", scale: 1, bias: 1 } },
    b("BG4 Mosaic", 3, "Off", "On"),
    b("BG3 Mosaic", 2, "Off", "On"),
    b("BG2 Mosaic", 1, "Off", "On"),
    b("BG1 Mosaic", 0, "Off", "On"),
];
static SNES_BGSC_FIELDS: &[MmioFieldDesc] = &[hex_addr("Tilemap Base", 7, 2, 11, 0), e("Map Size", 1, 0, SNES_SC_SIZE_ENUM)];
static SNES_BG12NBA_FIELDS: &[MmioFieldDesc] = &[hex_addr("BG2 Tile Base", 7, 4, 13, 0), hex_addr("BG1 Tile Base", 3, 0, 13, 0)];
static SNES_BG34NBA_FIELDS: &[MmioFieldDesc] = &[hex_addr("BG4 Tile Base", 7, 4, 13, 0), hex_addr("BG3 Tile Base", 3, 0, 13, 0)];
static SNES_TM_FIELDS: &[MmioFieldDesc] = &[
    b("OBJ", 4, "Off", "On"),
    b("BG4", 3, "Off", "On"),
    b("BG3", 2, "Off", "On"),
    b("BG2", 1, "Off", "On"),
    b("BG1", 0, "Off", "On"),
];
static SNES_CGADSUB_FIELDS: &[MmioFieldDesc] = &[
    b("Math Op", 7, "Add", "Subtract"),
    b("Half Color", 6, "Off", "Half"),
    b("Backdrop", 5, "Off", "On"),
    b("OBJ 4-7", 4, "Off", "On"),
    b("BG4", 3, "Off", "On"),
    b("BG3", 2, "Off", "On"),
    b("BG2", 1, "Off", "On"),
    b("BG1", 0, "Off", "On"),
];
static SNES_NMITIMEN_FIELDS: &[MmioFieldDesc] = &[
    b("VBlank NMI", 7, "Off", "Enable"),
    b("V-IRQ", 5, "Off", "Enable"),
    b("H-IRQ", 4, "Off", "Enable"),
    b("Auto Joypad Read", 0, "Off", "Enable"),
];
static SNES_HDMAEN_FIELDS: &[MmioFieldDesc] = &[
    b("Ch7", 7, "Off", "On"),
    b("Ch6", 6, "Off", "On"),
    b("Ch5", 5, "Off", "On"),
    b("Ch4", 4, "Off", "On"),
    b("Ch3", 3, "Off", "On"),
    b("Ch2", 2, "Off", "On"),
    b("Ch1", 1, "Off", "On"),
    b("Ch0", 0, "Off", "On"),
];
static SNES_DMAP_STEP_ENUM: &[(u64, &str)] = &[(0, "Increment"), (1, "Fixed"), (2, "Decrement"), (3, "Fixed")];
static SNES_DMAP_FIELDS: &[MmioFieldDesc] = &[
    b("Direction", 7, "CPU->PPU", "PPU->CPU"),
    b("HDMA Indirect", 6, "Direct", "Indirect"),
    e("A-Bus Step", 4, 3, SNES_DMAP_STEP_ENUM),
    u("Transfer Mode", 2, 0, ""),
];
static SNES_APUIO_FIELDS: &[MmioFieldDesc] = &[u("Port Byte", 7, 0, "")];

static SNES_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "PPU", address: 0x2100, addr_text: "$2100", name: "INIDISP", label: "Display Control", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "INIDISP" }, fields: SNES_INIDISP_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2101, addr_text: "$2101", name: "OBSEL", label: "Object Size & Base", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "OBSEL" }, fields: SNES_OBSEL_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2105, addr_text: "$2105", name: "BGMODE", label: "BG Mode & Tile Sizes", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BGMODE" }, fields: SNES_BGMODE_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2106, addr_text: "$2106", name: "MOSAIC", label: "Mosaic Filter", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "MOSAIC" }, fields: SNES_MOSAIC_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2107, addr_text: "$2107", name: "BG1SC", label: "BG1 Tilemap Address", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BG1SC" }, fields: SNES_BGSC_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2108, addr_text: "$2108", name: "BG2SC", label: "BG2 Tilemap Address", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BG2SC" }, fields: SNES_BGSC_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2109, addr_text: "$2109", name: "BG3SC", label: "BG3 Tilemap Address", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BG3SC" }, fields: SNES_BGSC_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x210A, addr_text: "$210A", name: "BG4SC", label: "BG4 Tilemap Address", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BG4SC" }, fields: SNES_BGSC_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x210B, addr_text: "$210B", name: "BG12NBA", label: "BG1/2 Character Base", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BG12NBA" }, fields: SNES_BG12NBA_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x210C, addr_text: "$210C", name: "BG34NBA", label: "BG3/4 Character Base", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "BG34NBA" }, fields: SNES_BG34NBA_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x212C, addr_text: "$212C", name: "TM", label: "Main Screen Layers", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "TM" }, fields: SNES_TM_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x212D, addr_text: "$212D", name: "TS", label: "Sub Screen Layers", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "TS" }, fields: SNES_TM_FIELDS },
    MmioRegDesc { group: "PPU", address: 0x2131, addr_text: "$2131", name: "CGADSUB", label: "Color Math Designation", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PPU", reg: "CGADSUB" }, fields: SNES_CGADSUB_FIELDS },
    MmioRegDesc { group: "CPU/NMI", address: 0x4200, addr_text: "$4200", name: "NMITIMEN", label: "Interrupt & Joypad Enable", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Space { space: "IO", offset: 0x200, big_endian: false }, fields: SNES_NMITIMEN_FIELDS },
    MmioRegDesc { group: "DMA/HDMA", address: 0x420C, addr_text: "$420C", name: "HDMAEN", label: "HDMA Channel Enable", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Space { space: "IO", offset: 0x20C, big_endian: false }, fields: SNES_HDMAEN_FIELDS },
    MmioRegDesc { group: "DMA/HDMA", address: 0x4300, addr_text: "$4300", name: "DMAP0", label: "DMA Channel 0 Parameters", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Space { space: "IO", offset: 0x300, big_endian: false }, fields: SNES_DMAP_FIELDS },
    MmioRegDesc { group: "DMA/HDMA", address: 0x4310, addr_text: "$4310", name: "DMAP1", label: "DMA Channel 1 Parameters", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Space { space: "IO", offset: 0x310, big_endian: false }, fields: SNES_DMAP_FIELDS },
    MmioRegDesc { group: "APU", address: 0x2140, addr_text: "$2140", name: "APUIO0", label: "SPC700 Communication Port 0", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "APU", reg: "APUIO0" }, fields: SNES_APUIO_FIELDS },
];

// ---- Game Boy / GBC ------------------------------------------------------------------------------------------------

static GB_LCDC_FIELDS: &[MmioFieldDesc] = &[
    b("LCD Enable", 7, "Off", "On"),
    b("Window Tile Map", 6, "$9800-$9BFF", "$9C00-$9FFF"),
    b("Window Enable", 5, "Off", "On"),
    b("BG & Win Tile Data", 4, "$8800 (Signed)", "$8000 (Unsigned)"),
    b("BG Tile Map", 3, "$9800-$9BFF", "$9C00-$9FFF"),
    b("OBJ Size", 2, "8x8", "8x16"),
    b("OBJ Enable", 1, "Off", "On"),
    b("BG/Window Enable", 0, "Off", "On"),
];
static GB_PPU_MODE_ENUM: &[(u64, &str)] = &[(0, "Mode 0 (HBlank)"), (1, "Mode 1 (VBlank)"), (2, "Mode 2 (OAM)"), (3, "Mode 3 (Drawing)")];
static GB_STAT_FIELDS: &[MmioFieldDesc] = &[
    b("LYC=LY IRQ", 6, "Off", "Enable"),
    b("Mode 2 OAM IRQ", 5, "Off", "Enable"),
    b("Mode 1 VBlank IRQ", 4, "Off", "Enable"),
    b("Mode 0 HBlank IRQ", 3, "Off", "Enable"),
    b("LYC == LY", 2, "No", "Match"),
    e("PPU Mode", 1, 0, GB_PPU_MODE_ENUM),
];
static GB_BYTE_PX_FIELDS: &[MmioFieldDesc] = &[u("Value", 7, 0, "px")];
static GB_TAC_CLK_ENUM: &[(u64, &str)] = &[(0, "4096 Hz"), (1, "262144 Hz"), (2, "65536 Hz"), (3, "16384 Hz")];
static GB_TAC_FIELDS: &[MmioFieldDesc] = &[b("Timer Enable", 2, "Stop", "Run"), e("Clock Select", 1, 0, GB_TAC_CLK_ENUM)];
static GB_IRQ_FIELDS: &[MmioFieldDesc] = &[
    b("Joypad", 4, "Off", "On"),
    b("Serial", 3, "Off", "On"),
    b("Timer", 2, "Off", "On"),
    b("LCD STAT", 1, "Off", "On"),
    b("VBlank", 0, "Off", "On"),
];
static GB_KEY1_FIELDS: &[MmioFieldDesc] = &[b("Current Speed", 7, "Normal", "Double"), b("Prepare Switch", 0, "No", "Armed")];
static GB_NR52_FIELDS: &[MmioFieldDesc] = &[
    b("Audio Master Power", 7, "Off", "On"),
    b("CH4 Active", 3, "Off", "On"),
    b("CH3 Active", 2, "Off", "On"),
    b("CH2 Active", 1, "Off", "On"),
    b("CH1 Active", 0, "Off", "On"),
];

static GB_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "PPU", address: 0xFF40, addr_text: "$FF40", name: "LCDC", label: "LCD Control", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "LCDC" }, fields: GB_LCDC_FIELDS },
    MmioRegDesc { group: "PPU", address: 0xFF41, addr_text: "$FF41", name: "STAT", label: "LCD Status", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "STAT" }, fields: GB_STAT_FIELDS },
    MmioRegDesc { group: "PPU", address: 0xFF42, addr_text: "$FF42", name: "SCY", label: "Scroll Y", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "SCY" }, fields: GB_BYTE_PX_FIELDS },
    MmioRegDesc { group: "PPU", address: 0xFF43, addr_text: "$FF43", name: "SCX", label: "Scroll X", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "SCX" }, fields: GB_BYTE_PX_FIELDS },
    MmioRegDesc { group: "PPU", address: 0xFF44, addr_text: "$FF44", name: "LY", label: "Current Scanline", bits: 8, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "PPU", reg: "LY" }, fields: GB_BYTE_PX_FIELDS },
    MmioRegDesc { group: "PPU", address: 0xFF45, addr_text: "$FF45", name: "LYC", label: "LY Compare", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "LYC" }, fields: GB_BYTE_PX_FIELDS },
    MmioRegDesc { group: "Timer/IRQ", address: 0xFF07, addr_text: "$FF07", name: "TAC", label: "Timer Control", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "Timer", reg: "TAC" }, fields: GB_TAC_FIELDS },
    MmioRegDesc { group: "Timer/IRQ", address: 0xFFFF, addr_text: "$FFFF", name: "IE", label: "Interrupt Enable", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "Interrupts", reg: "IE" }, fields: GB_IRQ_FIELDS },
    MmioRegDesc { group: "Timer/IRQ", address: 0xFF0F, addr_text: "$FF0F", name: "IF", label: "Interrupt Flag", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "Interrupts", reg: "IF" }, fields: GB_IRQ_FIELDS },
    MmioRegDesc { group: "DMA/GBC", address: 0xFF4D, addr_text: "$FF4D", name: "KEY1", label: "GBC Speed Switch", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PPU", reg: "KEY1" }, fields: GB_KEY1_FIELDS },
    MmioRegDesc { group: "APU", address: 0xFF26, addr_text: "$FF26", name: "NR52", label: "Sound Control", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "APU", reg: "Power" }, fields: GB_NR52_FIELDS },
];

// ---- Master System / Game Gear / SG-1000 ---------------------------------------------------------------------------

static SMS_R0_FIELDS: &[MmioFieldDesc] = &[
    b("V-Scroll Lock (Cols 24-31)", 7, "Off", "Locked"),
    b("H-Scroll Lock (Rows 0-1)", 6, "Off", "Locked"),
    b("Hide Leftmost Column", 5, "Show", "Blank"),
    b("Line Interrupt", 4, "Off", "Enable"),
    b("Shift Sprites Left 8px", 3, "Off", "Shift"),
    b("Mode 4", 2, "TMS", "Mode 4"),
    b("M2 (Height Mode)", 1, "Off", "On"),
    b("Disable Sync", 0, "Normal", "Disabled"),
];
static SMS_R1_FIELDS: &[MmioFieldDesc] = &[
    b("Display Enable", 6, "Blank", "On"),
    b("Frame Interrupt", 5, "Off", "Enable"),
    b("M1 (224-line)", 4, "Off", "On"),
    b("M3 (240-line)", 3, "Off", "On"),
    b("Sprite Size", 1, "8x8", "8x16"),
    b("Sprite Zoom", 0, "1x", "2x"),
];
static SMS_R2_FIELDS: &[MmioFieldDesc] = &[hex_addr("Name Table Base", 3, 1, 11, 0)];
static SMS_R5_FIELDS: &[MmioFieldDesc] = &[hex_addr("SAT Base", 6, 1, 8, 0)];
static SMS_R6_FIELDS: &[MmioFieldDesc] = &[b("Sprite Tile Bank", 2, "$0000", "$2000")];
static SMS_R7_FIELDS: &[MmioFieldDesc] = &[u("Backdrop Palette Entry", 3, 0, "")];
static SMS_STATUS_FIELDS: &[MmioFieldDesc] = &[
    b("Frame Interrupt", 7, "Clear", "Pending"),
    b("Sprite Overflow", 6, "Clear", "Overflow"),
    b("Sprite Collision", 5, "Clear", "Collision"),
];
static SMS_MEMCTRL_FIELDS: &[MmioFieldDesc] = &[
    b("Expansion Disable", 7, "Enabled", "Disabled"),
    b("Cartridge Disable", 6, "Enabled", "Disabled"),
    b("Card Disable", 5, "Enabled", "Disabled"),
    b("Work RAM Disable", 4, "Enabled", "Disabled"),
    b("BIOS Disable", 3, "Enabled", "Disabled"),
    b("I/O Chip Disable", 2, "Enabled", "Disabled"),
];
static SMS_PSG_VOL_FIELDS: &[MmioFieldDesc] = &[u("Attenuation", 3, 0, "/15")];
static SMS_MAPPER_FIELDS: &[MmioFieldDesc] = &[b("RAM Enable", 4, "ROM", "Cart RAM"), u("RAM Bank", 2, 2, "")];

static SMS_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "VDP", address: 0x00, addr_text: "VDP R0", name: "R0", label: "Mode Control 1", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R0" }, fields: SMS_R0_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x01, addr_text: "VDP R1", name: "R1", label: "Mode Control 2", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R1" }, fields: SMS_R1_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x02, addr_text: "VDP R2", name: "R2", label: "Name Table Base", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R2" }, fields: SMS_R2_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x05, addr_text: "VDP R5", name: "R5", label: "Sprite Attribute Table Base", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R5" }, fields: SMS_R5_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x06, addr_text: "VDP R6", name: "R6", label: "Sprite Pattern Generator", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R6" }, fields: SMS_R6_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x07, addr_text: "VDP R7", name: "R7", label: "Overscan / Backdrop Color", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R7" }, fields: SMS_R7_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x08, addr_text: "VDP R8", name: "R8", label: "Background Scroll X", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R8" }, fields: GB_BYTE_PX_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x09, addr_text: "VDP R9", name: "R9", label: "Background Scroll Y", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "R9" }, fields: GB_BYTE_PX_FIELDS },
    MmioRegDesc { group: "VDP", address: 0xBF, addr_text: "Port $BF", name: "STATUS", label: "VDP Status Flags", bits: 8, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Status" }, fields: SMS_STATUS_FIELDS },
    MmioRegDesc { group: "PSG", address: 0x7F, addr_text: "PSG Ch0", name: "VOLUME0", label: "PSG Tone 0 Attenuation", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "PSG", reg: "Volume0" }, fields: SMS_PSG_VOL_FIELDS },
    MmioRegDesc { group: "IO/Memory", address: 0x3E, addr_text: "Port $3E", name: "MEMCTRL", label: "Memory Control", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "IO", reg: "MemoryControl" }, fields: SMS_MEMCTRL_FIELDS },
    MmioRegDesc { group: "Mapper", address: 0xFFFC, addr_text: "$FFFC", name: "CONTROL", label: "Sega Mapper Control", bits: 8, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "Board", reg: "Control" }, fields: SMS_MAPPER_FIELDS },
];

// ---- Genesis / Mega Drive / Sega CD / 32X --------------------------------------------------------------------------

static MD_MODE1_FIELDS: &[MmioFieldDesc] = &[
    b("H-Blank IRQ", 4, "Off", "Enable"),
    b("Full Color Palette", 2, "3-bit", "9-bit"),
    b("HV Counter Latch", 1, "Free", "Latched"),
];
static MD_MODE2_FIELDS: &[MmioFieldDesc] = &[
    b("Display Enable", 6, "Blank", "On"),
    b("V-Blank IRQ", 5, "Off", "Enable"),
    b("DMA Enable", 4, "Off", "Enable"),
    b("Vertical Mode", 3, "V28 (224)", "V30 (240)"),
    b("Genesis Mode 5", 2, "Mode 4", "Mode 5"),
];
static MD_HSCROLL_ENUM: &[(u64, &str)] = &[(0, "Full Screen"), (1, "Invalid"), (2, "Per 8px Cell"), (3, "Per Scanline")];
static MD_MODE3_FIELDS: &[MmioFieldDesc] = &[
    b("External IRQ", 3, "Off", "Enable"),
    b("V-Scroll Mode", 2, "Full Screen", "Per 2-Cell"),
    e("H-Scroll Mode", 1, 0, MD_HSCROLL_ENUM),
];
static MD_INTERLACE_ENUM: &[(u64, &str)] = &[(0, "None"), (1, "Interlace"), (2, "Invalid"), (3, "Double-Res Interlace")];
static MD_MODE4_FIELDS: &[MmioFieldDesc] = &[
    b("H-Width (RS1)", 7, "H32 (256)", "H40 (320)"),
    b("Shadow/Highlight", 3, "Off", "On"),
    e("Interlace Mode", 2, 1, MD_INTERLACE_ENUM),
    b("H-Width (RS0)", 0, "H32", "H40"),
];
static MD_PLANE_SIZE_ENUM: &[(u64, &str)] = &[(0, "32 tiles"), (1, "64 tiles"), (2, "Invalid"), (3, "128 tiles")];
static MD_PLANE_SIZE_FIELDS: &[MmioFieldDesc] = &[
    e("Plane Height", 5, 4, MD_PLANE_SIZE_ENUM),
    e("Plane Width", 1, 0, MD_PLANE_SIZE_ENUM),
];
static MD_DMA_MODE_ENUM: &[(u64, &str)] = &[(0, "68K->VRAM"), (1, "68K->VRAM"), (2, "VRAM Fill"), (3, "VRAM Copy")];
static MD_DMA_SRC_HI_FIELDS: &[MmioFieldDesc] = &[e("DMA Mode", 7, 6, MD_DMA_MODE_ENUM), u("Source High Bits", 5, 0, "")];
static MD_VDP_STATUS_FIELDS: &[MmioFieldDesc] = &[
    b("FIFO Empty", 9, "No", "Empty"),
    b("FIFO Full", 8, "No", "Full"),
    b("V-Int Pending", 7, "No", "Pending"),
    b("Sprite Overflow", 6, "No", "Overflow"),
    b("Sprite Collision", 5, "No", "Collision"),
    b("Odd Frame", 4, "Even", "Odd"),
    b("In VBlank", 3, "Active", "VBlank"),
    b("In HBlank", 2, "Active", "HBlank"),
    b("DMA Busy", 1, "Idle", "Busy"),
    b("Region", 0, "NTSC", "PAL"),
];
static MD_Z80_BUSREQ_FIELDS: &[MmioFieldDesc] = &[b("Z80 Bus Request", 8, "Z80 Runs", "68K Holds Bus")];
static MD_YM_STATUS_FIELDS: &[MmioFieldDesc] = &[b("Busy", 7, "Ready", "Busy"), b("Timer B Overflow", 1, "No", "Yes"), b("Timer A Overflow", 0, "No", "Yes")];
static MD_32X_ADAPTER_FIELDS: &[MmioFieldDesc] = &[b("FM (VDP Access)", 15, "MD", "SH-2"), b("REN (SH-2 Reset)", 1, "Reset", "Run"), b("ADEN (32X Enable)", 0, "Off", "On")];

static GENESIS_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "VDP", address: 0x00, addr_text: "VDP R00", name: "MODE1", label: "VDP Mode Register 1", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Reg00" }, fields: MD_MODE1_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x01, addr_text: "VDP R01", name: "MODE2", label: "VDP Mode Register 2", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Reg01" }, fields: MD_MODE2_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x0B, addr_text: "VDP R11", name: "MODE3", label: "VDP Mode Register 3", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Reg0B" }, fields: MD_MODE3_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x0C, addr_text: "VDP R12", name: "MODE4", label: "VDP Mode Register 4", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Reg0C" }, fields: MD_MODE4_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x10, addr_text: "VDP R16", name: "PLANESIZE", label: "Plane A/B Dimensions", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Reg10" }, fields: MD_PLANE_SIZE_FIELDS },
    MmioRegDesc { group: "VDP", address: 0x17, addr_text: "VDP R23", name: "DMASRCHI", label: "DMA Source High & Mode", bits: 8, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Reg17" }, fields: MD_DMA_SRC_HI_FIELDS },
    MmioRegDesc { group: "VDP", address: 0xC00004, addr_text: "$C00004", name: "VDPSTAT", label: "VDP Status", bits: 16, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "VDP", reg: "Status" }, fields: MD_VDP_STATUS_FIELDS },
    MmioRegDesc { group: "Bus/Z80", address: 0xA11100, addr_text: "$A11100", name: "Z80BUSREQ", label: "Z80 Bus Request", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "Bus", reg: "Z80BusReq" }, fields: MD_Z80_BUSREQ_FIELDS },
    MmioRegDesc { group: "YM2612/PSG", address: 0xA04000, addr_text: "$A04000", name: "YMSTAT", label: "YM2612 FM Status", bits: 8, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "YM2612", reg: "Status" }, fields: MD_YM_STATUS_FIELDS },
    MmioRegDesc { group: "SegaCD/32X", address: 0xA15100, addr_text: "$A15100", name: "ADAPTER", label: "32X Adapter Control", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "32X", reg: "Adapter" }, fields: MD_32X_ADAPTER_FIELDS },
];

// ---- PlayStation 1 -------------------------------------------------------------------------------------------------

static PSX_TEX_DEPTH_ENUM: &[(u64, &str)] = &[(0, "4-bit CLUT"), (1, "8-bit CLUT"), (2, "15-bit Direct"), (3, "Reserved")];
static PSX_SEMI_TRANS_ENUM: &[(u64, &str)] = &[(0, "0.5B + 0.5F"), (1, "B + F"), (2, "B - F"), (3, "B + 0.25F")];
static PSX_HRES_ENUM: &[(u64, &str)] = &[(0, "256"), (1, "320"), (2, "512"), (3, "640")];
static PSX_GPUSTAT_FIELDS: &[MmioFieldDesc] = &[
    b("Even/Odd Interlace", 31, "Even", "Odd"),
    b("Ready Receive DMA", 28, "Busy", "Ready"),
    b("Ready Send VRAM", 27, "Busy", "Ready"),
    b("Ready Cmd Word", 26, "Busy", "Ready"),
    b("IRQ1", 24, "Off", "Active"),
    b("Display Disable", 23, "Enabled", "Disabled"),
    b("Vertical Interlace", 22, "Off", "On"),
    b("Color Depth", 21, "15-bit", "24-bit"),
    b("Video Mode", 20, "NTSC", "PAL"),
    b("Vertical Res", 19, "240", "480"),
    e("Horizontal Res 1", 18, 17, PSX_HRES_ENUM),
    b("Horizontal Res 2 (368)", 16, "Standard", "368"),
    b("Mask Check", 12, "Off", "Preserve"),
    b("Mask Set", 11, "Off", "Set"),
    b("Draw to Display", 10, "Forbidden", "Allowed"),
    b("Dither", 9, "Off", "On"),
    e("Texture Depth", 8, 7, PSX_TEX_DEPTH_ENUM),
    e("Semi-Transparency", 6, 5, PSX_SEMI_TRANS_ENUM),
    u("TexPage Y", 4, 4, "x256"),
    u("TexPage X", 3, 0, "x64"),
];
static PSX_DICR_FIELDS: &[MmioFieldDesc] = &[
    b("Master IRQ Flag", 31, "Clear", "Active"),
    b("Master IRQ Enable", 23, "Off", "Enable"),
    u("Channel IRQ Enable", 22, 16, ""),
    b("Force IRQ", 15, "Off", "Force"),
];
static PSX_CHCR_FIELDS: &[MmioFieldDesc] = &[
    b("Start/Trigger", 28, "No", "Trigger"),
    b("Start/Busy", 24, "Idle", "Active"),
    u("Sync Mode", 10, 9, ""),
    b("Step", 1, "+4", "-4"),
    b("Direction", 0, "To RAM", "From RAM"),
];
static PSX_IRQ_FIELDS: &[MmioFieldDesc] = &[
    b("Controller/MemCard", 7, "Off", "On"),
    b("Timer 2", 6, "Off", "On"),
    b("Timer 1", 5, "Off", "On"),
    b("Timer 0", 4, "Off", "On"),
    b("DMA", 3, "Off", "On"),
    b("CDROM", 2, "Off", "On"),
    b("GPU", 1, "Off", "On"),
    b("VBlank", 0, "Off", "On"),
];
static PSX_SPUCNT_FIELDS: &[MmioFieldDesc] = &[
    b("SPU Enable", 15, "Off", "On"),
    b("Unmute SPU", 14, "Muted", "Unmuted"),
    b("Reverb Master", 7, "Off", "On"),
    b("IRQ9 Enable", 6, "Off", "On"),
    u("Sound RAM Mode", 5, 4, ""),
    b("CD Audio Enable", 0, "Off", "On"),
];

static PSX_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "GPU", address: 0x1F80_1814, addr_text: "$1F801814", name: "GPUSTAT", label: "GPU Status", bits: 32, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "GPU", reg: "GPUSTAT" }, fields: PSX_GPUSTAT_FIELDS },
    MmioRegDesc { group: "DMA", address: 0x1F80_10F4, addr_text: "$1F8010F4", name: "DICR", label: "DMA Interrupt Control", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "DMA", reg: "DICR" }, fields: PSX_DICR_FIELDS },
    MmioRegDesc { group: "DMA", address: 0x1F80_10A8, addr_text: "$1F8010A8", name: "D2_CHCR", label: "DMA2 (GPU) Channel Control", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "DMA", reg: "D2_CHCR" }, fields: PSX_CHCR_FIELDS },
    MmioRegDesc { group: "DMA", address: 0x1F80_10E8, addr_text: "$1F8010E8", name: "D6_CHCR", label: "DMA6 (OTC) Channel Control", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "DMA", reg: "D6_CHCR" }, fields: PSX_CHCR_FIELDS },
    MmioRegDesc { group: "IRQ/Timers", address: 0x1F80_1070, addr_text: "$1F801070", name: "I_STAT", label: "Interrupt Status", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "IRQ", reg: "I_STAT" }, fields: PSX_IRQ_FIELDS },
    MmioRegDesc { group: "IRQ/Timers", address: 0x1F80_1074, addr_text: "$1F801074", name: "I_MASK", label: "Interrupt Mask", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "IRQ", reg: "I_MASK" }, fields: PSX_IRQ_FIELDS },
    MmioRegDesc { group: "SPU/CDROM", address: 0x1F80_1DAA, addr_text: "$1F801DAA", name: "SPUCNT", label: "SPU Control", bits: 16, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "SPU", reg: "SPUCNT" }, fields: PSX_SPUCNT_FIELDS },
];

// ---- Nintendo 64 ---------------------------------------------------------------------------------------------------

static N64_SP_STATUS_FIELDS: &[MmioFieldDesc] = &[
    u("Signals 0-7", 14, 7, ""),
    b("Interrupt on Break", 6, "Off", "On"),
    b("Single Step", 5, "Off", "On"),
    b("IO Full", 4, "No", "Full"),
    b("DMA Full", 3, "No", "Full"),
    b("DMA Busy", 2, "Idle", "Busy"),
    b("Broke", 1, "No", "Broke"),
    b("Halted", 0, "Running", "Halted"),
];
static N64_DPC_STATUS_FIELDS: &[MmioFieldDesc] = &[
    b("Buffer Ready", 7, "No", "Ready"),
    b("Command Busy", 6, "Idle", "Busy"),
    b("Pipe Busy", 5, "Idle", "Busy"),
    b("TMEM Busy", 4, "Idle", "Busy"),
    b("Flush", 2, "Off", "Flush"),
    b("Freeze", 1, "Running", "Frozen"),
    b("XBUS DMEM DMA", 0, "RDRAM", "DMEM"),
];
static N64_VI_BPP_ENUM: &[(u64, &str)] = &[(0, "Blank/Off"), (1, "Reserved"), (2, "16-bit RGBA5551"), (3, "32-bit RGBA8888")];
static N64_VI_AA_ENUM: &[(u64, &str)] = &[(0, "AA + Resample (Always)"), (1, "AA + Resample (If Needed)"), (2, "Resample Only"), (3, "Neither")];
static N64_VI_STATUS_FIELDS: &[MmioFieldDesc] = &[
    b("Pixel Advance", 16, "Off", "On"),
    e("AA Mode", 9, 8, N64_VI_AA_ENUM),
    b("Serrate (Interlace)", 6, "Progressive", "Interlaced"),
    b("Divot Filter", 4, "Off", "On"),
    b("Gamma Enable", 3, "Off", "On"),
    b("Gamma Dither", 2, "Off", "On"),
    e("Pixel Type", 1, 0, N64_VI_BPP_ENUM),
];
static N64_VI_ORIGIN_FIELDS: &[MmioFieldDesc] = &[hex_addr("Framebuffer Base", 23, 0, 0, 0)];
static N64_VI_WIDTH_FIELDS: &[MmioFieldDesc] = &[u("Stride", 11, 0, "px")];
static N64_VI_V_CURRENT_FIELDS: &[MmioFieldDesc] = &[u("Half-Line", 9, 0, "")];
static N64_MI_INTR_FIELDS: &[MmioFieldDesc] = &[
    b("DP (RDP)", 5, "Off", "On"),
    b("PI (Cart DMA)", 4, "Off", "On"),
    b("VI (VBlank)", 3, "Off", "On"),
    b("AI (Audio)", 2, "Off", "On"),
    b("SI (PIF)", 1, "Off", "On"),
    b("SP (RSP)", 0, "Off", "On"),
];
static N64_PI_STATUS_FIELDS: &[MmioFieldDesc] = &[b("Interrupt", 3, "Clear", "Pending"), b("Error", 2, "Clear", "Error"), b("IO Busy", 1, "Idle", "Busy"), b("DMA Busy", 0, "Idle", "Busy")];
static N64_AI_STATUS_FIELDS: &[MmioFieldDesc] = &[b("FIFO Full", 31, "No", "Full"), b("DMA Busy", 30, "Idle", "Busy")];

static N64_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "RCP/MI/SP", address: 0x0404_0010, addr_text: "$04040010", name: "SP_STATUS", label: "RSP Status", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "RSP", reg: "SP_STATUS" }, fields: N64_SP_STATUS_FIELDS },
    MmioRegDesc { group: "RCP/MI/SP", address: 0x0430_0008, addr_text: "$04300008", name: "MI_INTR", label: "MIPS Interface Interrupts", bits: 32, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "MI", reg: "MI_INTR" }, fields: N64_MI_INTR_FIELDS },
    MmioRegDesc { group: "RCP/MI/SP", address: 0x0430_000C, addr_text: "$0430000C", name: "MI_INTR_MASK", label: "MIPS Interface Mask", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "MI", reg: "MI_INTR_MASK" }, fields: N64_MI_INTR_FIELDS },
    MmioRegDesc { group: "RDP/DP", address: 0x0410_000C, addr_text: "$0410000C", name: "DPC_STATUS", label: "RDP Command Status", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "RDP", reg: "DPC_STATUS" }, fields: N64_DPC_STATUS_FIELDS },
    MmioRegDesc { group: "VI", address: 0x0440_0000, addr_text: "$04400000", name: "VI_STATUS", label: "Video Interface Control", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "VI", reg: "VI_STATUS" }, fields: N64_VI_STATUS_FIELDS },
    MmioRegDesc { group: "VI", address: 0x0440_0004, addr_text: "$04400004", name: "VI_ORIGIN", label: "VI Framebuffer Origin", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "VI", reg: "VI_ORIGIN" }, fields: N64_VI_ORIGIN_FIELDS },
    MmioRegDesc { group: "VI", address: 0x0440_0008, addr_text: "$04400008", name: "VI_WIDTH", label: "VI Framebuffer Width", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "VI", reg: "VI_WIDTH" }, fields: N64_VI_WIDTH_FIELDS },
    MmioRegDesc { group: "VI", address: 0x0440_0010, addr_text: "$04400010", name: "VI_V_CURRENT", label: "VI Current Half-Line", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "VI", reg: "VI_V_CURRENT" }, fields: N64_VI_V_CURRENT_FIELDS },
    MmioRegDesc { group: "AI/PI/SI", address: 0x0460_0010, addr_text: "$04600010", name: "PI_STATUS", label: "Peripheral Interface Status", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "PI", reg: "PI_STATUS" }, fields: N64_PI_STATUS_FIELDS },
    MmioRegDesc { group: "AI/PI/SI", address: 0x0450_000C, addr_text: "$0450000C", name: "AI_STATUS", label: "Audio Interface Status", bits: 32, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "AI", reg: "AI_STATUS" }, fields: N64_AI_STATUS_FIELDS },
];

// ---- PlayStation 2 -------------------------------------------------------------------------------------------------

static PS2_PMODE_FIELDS: &[MmioFieldDesc] = &[
    u("Fixed Alpha (ALP)", 15, 8, ""),
    b("SLBG (Blend Target)", 7, "Circuit 2", "BGColor"),
    b("AMOD", 6, "Circuit 1", "Circuit 2"),
    b("MMOD", 5, "Circuit 1 Alpha", "ALP Register"),
    b("Read Circuit 2", 1, "Off", "Enable"),
    b("Read Circuit 1", 0, "Off", "Enable"),
];
static PS2_SMODE2_FIELDS: &[MmioFieldDesc] = &[
    u("DPMS", 3, 2, ""),
    b("FFMD", 1, "FIELD", "FRAME"),
    b("Interlace (INT)", 0, "Progressive", "Interlaced"),
];
static PS2_CSR_FIELDS: &[MmioFieldDesc] = &[
    u("FIFO Status", 15, 14, ""),
    b("Field", 13, "Even", "Odd"),
    b("EDWINT", 4, "Clear", "Pending"),
    b("VSINT", 3, "Clear", "Pending"),
    b("HSINT", 2, "Clear", "Pending"),
    b("FINISH", 1, "Clear", "Pending"),
    b("SIGNAL", 0, "Clear", "Pending"),
];
static PS2_D_CTRL_FIELDS: &[MmioFieldDesc] = &[b("DMA Enable", 0, "Off", "Enable"), b("Cycle Stealing", 1, "Off", "On")];
static PS2_INTC_FIELDS: &[MmioFieldDesc] = &[
    b("Timers", 9, "Off", "On"),
    b("VIF1", 5, "Off", "On"),
    b("VIF0", 4, "Off", "On"),
    b("VBlank End", 3, "Off", "On"),
    b("VBlank Start", 2, "Off", "On"),
    b("SBUS", 1, "Off", "On"),
    b("GS", 0, "Off", "On"),
];
static PS2_GIF_STAT_FIELDS: &[MmioFieldDesc] = &[
    u("FIFO Quadwords", 28, 24, "qw"),
    b("PATH3 Masked (M3R)", 0, "Open", "Masked"),
    b("VIF1 Masked (M3P)", 1, "Open", "Masked"),
    b("Active PATH", 11, "Idle", "Busy"),
];
static PS2_VIF_STAT_FIELDS: &[MmioFieldDesc] = &[
    u("FIFO Quadwords", 28, 24, "qw"),
    b("Stalled (VSS)", 10, "No", "Stalled"),
    b("VIF Interrupt (INT)", 11, "Clear", "Active"),
    u("VPS Status", 1, 0, ""),
];

static PS2_REGS: &[MmioRegDesc] = &[
    MmioRegDesc { group: "GS", address: 0x1200_0000, addr_text: "$12000000", name: "PMODE", label: "GS PCRTC Mode", bits: 64, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "GS", reg: "PMODE" }, fields: PS2_PMODE_FIELDS },
    MmioRegDesc { group: "GS", address: 0x1200_0020, addr_text: "$12000020", name: "SMODE2", label: "GS Sync Mode 2", bits: 64, access: RegAccess::WriteOnly, backing: RegBacking::Unit { unit: "GS", reg: "SMODE2" }, fields: PS2_SMODE2_FIELDS },
    MmioRegDesc { group: "GS", address: 0x1200_1000, addr_text: "$12001000", name: "CSR", label: "GS System Status", bits: 64, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "GS", reg: "CSR" }, fields: PS2_CSR_FIELDS },
    MmioRegDesc { group: "DMAC", address: 0x1000_E000, addr_text: "$1000E000", name: "D_CTRL", label: "DMAC Control", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "DMAC", reg: "D_CTRL" }, fields: PS2_D_CTRL_FIELDS },
    MmioRegDesc { group: "INTC/Timers", address: 0x1000_F000, addr_text: "$1000F000", name: "INTC_STAT", label: "EE Interrupt Status", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "INTC", reg: "INTC_STAT" }, fields: PS2_INTC_FIELDS },
    MmioRegDesc { group: "INTC/Timers", address: 0x1000_F010, addr_text: "$1000F010", name: "INTC_MASK", label: "EE Interrupt Mask", bits: 32, access: RegAccess::ReadWrite, backing: RegBacking::Unit { unit: "INTC", reg: "INTC_MASK" }, fields: PS2_INTC_FIELDS },
    MmioRegDesc { group: "VIF/GIF", address: 0x1000_3020, addr_text: "$10003020", name: "GIF_STAT", label: "GIF Status", bits: 32, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "GIF", reg: "GIF_STAT" }, fields: PS2_GIF_STAT_FIELDS },
    MmioRegDesc { group: "VIF/GIF", address: 0x1000_3C00, addr_text: "$10003C00", name: "VIF1_STAT", label: "VIF1 Status", bits: 32, access: RegAccess::ReadOnly, backing: RegBacking::Unit { unit: "VIF", reg: "VIF1_STAT" }, fields: PS2_VIF_STAT_FIELDS },
];

/// Returns the static MMIO register table for `system` (empty slice if unknown).
pub fn schema(system: &str) -> &'static [MmioRegDesc] {
    match system {
        "nes" | "fds" => NES_REGS,
        "snes" => SNES_REGS,
        "gb" | "gbc" => GB_REGS,
        "sms" | "gg" | "sg1000" => SMS_REGS,
        "md" | "mcd" | "32x" => GENESIS_REGS,
        "psx" => PSX_REGS,
        "n64" => N64_REGS,
        "ps2" => PS2_REGS,
        _ => &[],
    }
}

/// Returns true when a static declarative MMIO descriptor table exists for `system`.
pub fn has_schema(system: &str) -> bool {
    !schema(system).is_empty()
}

/// Returns the ordered unique list of MMIO group names for `system`.
pub fn groups(system: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for desc in schema(system) {
        if !out.contains(&desc.group) {
            out.push(desc.group);
        }
    }
    out
}

/// Extracts bits `[lsb..=msb]` from `value`.
pub fn extract_bits(value: u64, msb: u8, lsb: u8) -> u64 {
    let width = msb.saturating_sub(lsb).saturating_add(1).min(64);
    let mask = if width == 64 { u64::MAX } else { (1u64 << width) - 1 };
    (value >> lsb) & mask
}

fn format_field(raw: u64, kind: FieldKind) -> (&'static str, String) {
    match kind {
        FieldKind::Bool { zero, one } => ("bool", if raw != 0 { one } else { zero }.to_string()),
        FieldKind::Enum(entries) => {
            let text = entries
                .iter()
                .find(|(k, _)| *k == raw)
                .map(|(_, label)| (*label).to_string())
                .unwrap_or_else(|| format!("0x{raw:X}"));
            ("enum", text)
        }
        FieldKind::Uint { unit, scale, bias } => {
            let scaled = (raw as i128) * i128::from(scale) + i128::from(bias);
            let text = if unit.is_empty() { format!("{scaled}") } else { format!("{scaled}{unit}") };
            ("uint", text)
        }
        FieldKind::HexAddr { shift_left, base } => {
            let addr = u64::from(base).wrapping_add(raw.wrapping_shl(u32::from(shift_left)));
            ("hex_addr", format!("${addr:04X}"))
        }
    }
}

/// Decodes all (or one filtered group of) MMIO registers for `system` using live Units and Memory spaces.
pub fn decode(
    system: &str,
    group_filter: Option<&str>,
    memory: &mut dyn Memory,
    units: &[Unit],
    unit_ids: &[(String, u32)],
    writable_units: bool,
) -> Vec<DecodedMmioReg> {
    let filter = group_filter.map(str::trim).filter(|g| !g.is_empty());
    let mut out = Vec::new();
    for desc in schema(system) {
        if let Some(want) = filter {
            if !desc.group.eq_ignore_ascii_case(want) {
                continue;
            }
        }
        let mut unit_id = None;
        let mut unit_name = None;
        let mut unit_reg = None;
        let mut writable = false;
        let (available, value) = match desc.backing {
            RegBacking::Unit { unit: uname, reg } => {
                if let Some(u_ref) = unit(units, uname) {
                    if let Some(val) = register(&u_ref.registers, reg) {
                        unit_id = unit_ids.iter().find(|(n, _)| n.eq_ignore_ascii_case(&u_ref.name)).map(|(_, id)| *id);
                        unit_name = Some(u_ref.name.clone());
                        unit_reg = u_ref.registers.iter().find(|(r, _)| r.eq_ignore_ascii_case(reg)).map(|(r, _)| r.clone());
                        writable = writable_units && desc.access != RegAccess::ReadOnly && unit_id.is_some();
                        (true, val)
                    } else {
                        (false, 0)
                    }
                } else {
                    (false, 0)
                }
            }
            RegBacking::Space { space, offset, big_endian } => {
                if let Some(sp) = find(memory, space).filter(|s| !s.side_effects && s.size > offset as i32).cloned() {
                    let nbytes = usize::from(desc.bits.div_ceil(8)).clamp(1, 8);
                    let addrs: Vec<i32> = (0..nbytes).map(|i| offset.wrapping_add(i as u32) as i32).collect();
                    let raw = memory.batch(&sp.name, &addrs);
                    let mut val = 0u64;
                    if big_endian {
                        for b in raw {
                            val = (val << 8) | u64::from(b);
                        }
                    } else {
                        for (i, b) in raw.into_iter().enumerate() {
                            val |= u64::from(b) << (8 * i);
                        }
                    }
                    (true, val)
                } else {
                    (false, 0)
                }
            }
            RegBacking::FlowShadow { bus_addr: _ } => (false, 0),
        };

        let fields = desc
            .fields
            .iter()
            .map(|f| {
                let raw = extract_bits(value, f.msb, f.lsb);
                let (kind, text) = format_field(raw, f.kind);
                DecodedMmioField { name: f.name, msb: f.msb, lsb: f.lsb, raw, text, kind }
            })
            .collect();

        out.push(DecodedMmioReg {
            group: desc.group,
            address: desc.address,
            addr_text: desc.addr_text,
            name: desc.name,
            label: desc.label,
            bits: desc.bits,
            access: desc.access.as_str(),
            value,
            available,
            unit_id,
            unit_name,
            unit_reg,
            writable,
            fields,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debug::TestMem;

    #[test]
    fn all_eight_native_systems_declare_non_empty_mmio_groups_and_valid_bitfields() {
        let systems = ["nes", "snes", "gb", "sms", "md", "psx", "n64", "ps2"];
        for sys in systems {
            assert!(has_schema(sys), "{sys} should have MMIO schema");
            let gs = groups(sys);
            assert!(gs.len() >= 3, "{sys} should expose multiple MMIO groups, got {gs:?}");
            for reg in schema(sys) {
                assert!(!reg.fields.is_empty(), "{sys}:{} must declare fields", reg.name);
                for f in reg.fields {
                    assert!(f.msb >= f.lsb && f.msb < reg.bits, "{sys}:{}.{} bit range invalid", reg.name, f.name);
                }
            }
        }
    }

    #[test]
    fn nes_ppu_and_snes_io_space_decode_bitfields_accurately() {
        let mut empty = TestMem::from_slices(&[]);
        let nes_units = [Unit {
            name: "PPU".into(),
            kind: "video".into(),
            registers: vec![("PPUCTRL".into(), 0xB5), ("PPUMASK".into(), 0x1E)],
        }];
        let nes_rows = decode("nes", Some("PPU"), &mut empty, &nes_units, &[("PPU".into(), 256)], true);
        let ctrl = nes_rows.iter().find(|r| r.name == "PPUCTRL").unwrap();
        assert!(ctrl.available);
        assert!(ctrl.writable);
        assert_eq!(ctrl.unit_id, Some(256));
        assert_eq!(ctrl.fields[0].text, "On");
        assert_eq!(ctrl.fields[2].text, "8x16");
        assert_eq!(ctrl.fields[3].text, "$1000");
        assert_eq!(ctrl.fields[5].text, "+32 (Down)");
        assert_eq!(ctrl.fields[6].text, "$2400");

        let mut io = vec![0u8; 0x400];
        io[0x200] = 0x81;
        io[0x20C] = 0x05;
        let mut snes_mem = TestMem::from_slices(&[("IO", io)]);
        let snes_rows = decode("snes", None, &mut snes_mem, &[], &[], false);
        let nmitimen = snes_rows.iter().find(|r| r.name == "NMITIMEN").unwrap();
        assert!(nmitimen.available);
        assert_eq!(nmitimen.value, 0x81);
        assert_eq!(nmitimen.fields[0].text, "Enable");
        assert_eq!(nmitimen.fields[3].text, "Enable");
        let hdmaen = snes_rows.iter().find(|r| r.name == "HDMAEN").unwrap();
        assert!(hdmaen.available);
        assert_eq!(hdmaen.value, 0x05);
    }

    #[test]
    fn n64_psx_genesis_gb_sms_ps2_unit_backings_decode_fields() {
        let mut empty = TestMem::from_slices(&[]);

        let n64_units = [Unit { name: "VI".into(), kind: "video".into(), registers: vec![("VI_STATUS".into(), 0x0000_0342)] }];
        let n64_rows = decode("n64", Some("VI"), &mut empty, &n64_units, &[], false);
        let vi = n64_rows.iter().find(|r| r.name == "VI_STATUS").unwrap();
        assert!(vi.available);
        assert_eq!(vi.fields.iter().find(|f| f.name == "Pixel Type").unwrap().text, "16-bit RGBA5551");
        assert_eq!(vi.fields.iter().find(|f| f.name == "Serrate (Interlace)").unwrap().text, "Interlaced");

        let gb_units = [Unit { name: "PPU".into(), kind: "video".into(), registers: vec![("LCDC".into(), 0x91)] }];
        let gb_rows = decode("gb", Some("PPU"), &mut empty, &gb_units, &[], false);
        let lcdc = gb_rows.iter().find(|r| r.name == "LCDC").unwrap();
        assert!(lcdc.available);
        assert_eq!(lcdc.fields.iter().find(|f| f.name == "LCD Enable").unwrap().text, "On");
        assert_eq!(lcdc.fields.iter().find(|f| f.name == "BG & Win Tile Data").unwrap().text, "$8000 (Unsigned)");

        let sms_units = [Unit { name: "VDP".into(), kind: "video".into(), registers: vec![("R0".into(), 0x14)] }];
        let sms_rows = decode("sms", Some("VDP"), &mut empty, &sms_units, &[], false);
        let r0 = sms_rows.iter().find(|r| r.name == "R0").unwrap();
        assert!(r0.available);
        assert_eq!(r0.fields.iter().find(|f| f.name == "Mode 4").unwrap().text, "Mode 4");

        let md_units = [Unit { name: "VDP".into(), kind: "video".into(), registers: vec![("Reg0C".into(), 0x81)] }];
        let md_rows = decode("md", Some("VDP"), &mut empty, &md_units, &[], false);
        assert_eq!(md_rows.iter().find(|r| r.name == "MODE4").unwrap().fields[0].text, "H40 (320)");

        let psx_units = [Unit { name: "GPU".into(), kind: "video".into(), registers: vec![("GPUSTAT".into(), 0x1C02_0080)] }];
        let psx_rows = decode("psx", Some("GPU"), &mut empty, &psx_units, &[], false);
        let gpustat = psx_rows.iter().find(|r| r.name == "GPUSTAT").unwrap();
        assert_eq!(gpustat.fields.iter().find(|f| f.name == "Texture Depth").unwrap().text, "8-bit CLUT");

        let ps2_units = [Unit { name: "GS".into(), kind: "video".into(), registers: vec![("PMODE".into(), 0x0000_8061)] }];
        let ps2_rows = decode("ps2", Some("GS"), &mut empty, &ps2_units, &[], false);
        let pmode = ps2_rows.iter().find(|r| r.name == "PMODE").unwrap();
        assert_eq!(pmode.fields.iter().find(|f| f.name == "Read Circuit 1").unwrap().text, "Enable");
    }
}
