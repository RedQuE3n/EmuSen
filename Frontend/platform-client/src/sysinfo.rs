//! Safe wrapper for ABI 51 `emusen_sys_telemetry_snapshot` (host hardware and EmuSen process telemetry).

use crate::error::Result;
use crate::out::json;
use crate::platform::Platform;
use serde_json::{Map, Value};

/// Builder for optional `paths_json` overrides passed to `emusen_sys_telemetry_snapshot`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TelemetryPaths {
    fields: Map<String, Value>,
}

impl TelemetryPaths {
    /// Sets a named Galaxia or ROM library directory override (`data_store`, `games`, `saves`, etc.).
    pub fn set_dir(&mut self, key: &str, path: &str) {
        self.fields.insert(key.to_owned(), Value::String(path.to_owned()));
    }

    /// Requests a synchronous or asynchronous storage footprint scan.
    pub fn set_storage_flags(&mut self, refresh_storage: bool, async_storage: bool) {
        self.fields.insert("refresh_storage".into(), Value::Bool(refresh_storage));
        self.fields.insert("async_storage".into(), Value::Bool(async_storage));
    }

    /// Serializes configured overrides into JSON for ABI 51.
    pub fn to_json_string(&self) -> String {
        Value::Object(self.fields.clone()).to_string()
    }
}

/// Owned JSON telemetry snapshot returned by `emusen_sys_telemetry_snapshot`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SysTelemetrySnapshot(pub Value);

impl SysTelemetrySnapshot {
    pub fn from_value(value: Value) -> Self {
        Self(value)
    }

    pub fn schema(&self) -> u64 {
        self.0.get("schema").and_then(Value::as_u64).unwrap_or(0)
    }

    pub fn host(&self) -> &Value {
        self.0.get("host").unwrap_or(&Value::Null)
    }

    pub fn process(&self) -> &Value {
        self.0.get("process").unwrap_or(&Value::Null)
    }

    pub fn cpu(&self) -> &Value {
        self.host().get("cpu").unwrap_or(&Value::Null)
    }

    pub fn host_memory(&self) -> Option<&Value> {
        self.host().get("memory").filter(|v| v.is_object())
    }

    pub fn host_gpu(&self) -> Option<&Value> {
        self.host().get("gpu").filter(|v| v.is_object())
    }

    pub fn mounts(&self) -> &[Value] {
        self.host().get("mounts").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn per_core(&self) -> &[Value] {
        self.cpu().get("per_core").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn pid(&self) -> u64 {
        self.process().get("pid").and_then(Value::as_u64).unwrap_or(0)
    }

    pub fn thread_groups(&self) -> Option<&Map<String, Value>> {
        self.process().get("thread_groups").and_then(Value::as_object)
    }

    pub fn process_memory(&self) -> Option<&Value> {
        self.process().get("memory").filter(|v| v.is_object())
    }

    pub fn process_gpu(&self) -> &Value {
        self.process().get("gpu").unwrap_or(&Value::Null)
    }

    pub fn storage(&self) -> &Value {
        self.process().get("storage").unwrap_or(&Value::Null)
    }

    pub fn storage_category(&self, name: &str) -> u64 {
        self.storage().get("categories").and_then(|c| c.get(name)).and_then(Value::as_u64).unwrap_or(0)
    }

    pub fn games_library_bytes(&self) -> Option<u64> {
        self.storage().get("games_library_bytes").and_then(Value::as_u64)
    }
}

impl Platform {
    /// Captures a host and EmuSen process telemetry snapshot using optional directory overrides.
    pub fn sys_telemetry_snapshot(&self, paths: Option<&TelemetryPaths>) -> Result<SysTelemetrySnapshot> {
        let encoded = paths.map(TelemetryPaths::to_json_string);
        self.sys_telemetry_snapshot_raw(encoded.as_deref())
    }

    /// Captures a host and EmuSen process telemetry snapshot from an optional raw `paths_json` string.
    pub fn sys_telemetry_snapshot_raw(&self, paths_json: Option<&str>) -> Result<SysTelemetrySnapshot> {
        let (ptr, len) = paths_json.map_or((std::ptr::null(), 0), |s| (s.as_ptr(), s.len()));
        let bytes = self
            .read(|out, out_len| unsafe { self.lib.emusen_sys_telemetry_snapshot(ptr, len, out, out_len) })?
            .unwrap_or_default();
        Ok(SysTelemetrySnapshot(json("sys_telemetry_snapshot", &bytes)?))
    }
}
