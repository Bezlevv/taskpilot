use windows_sys::Win32::System::Performance::*;

use super::util::to_wide;

pub struct PdhQuery {
    query: isize,
}

pub struct PdhCounter {
    counter: isize,
}

impl PdhQuery {
    pub fn new() -> Option<Self> {
        unsafe {
            let mut q: isize = 0;
            let st = PdhOpenQueryW(std::ptr::null(), 0, &mut q);
            if st != 0 {
                return None;
            }
            Some(Self { query: q })
        }
    }

    pub fn add(&self, path: &str) -> Option<PdhCounter> {
        let w = to_wide(path);
        unsafe {
            let mut c: isize = 0;
            let st = PdhAddEnglishCounterW(self.query, w.as_ptr(), 0, &mut c);
            if st != 0 {
                return None;
            }
            Some(PdhCounter { counter: c })
        }
    }

    pub fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }
}

impl Drop for PdhQuery {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

const PDH_MORE_DATA_CODE: u32 = 0x800007D2;

impl PdhCounter {
    /// Returns (instance_name, value) pairs for wildcard counters like "\\GPU Engine(*)\\...".
    /// Returns None when the counter cannot be sampled in this sample (e.g. first collect).
    pub fn array(&self) -> Option<Vec<(String, f64)>> {
        unsafe {
            let mut size: u32 = 0;
            let mut count: u32 = 0;
            let st = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut size,
                &mut count,
                std::ptr::null_mut(),
            );
            if st != PDH_MORE_DATA_CODE {
                return None;
            }
            if size == 0 || count == 0 {
                return Some(Vec::new());
            }
            // Align buffer for PDH_FMT_COUNTERVALUE_ITEM_W (contains f64).
            let words = (size as usize).div_ceil(8) + 1;
            let mut buf: Vec<u64> = vec![0; words];
            let mut size2 = size;
            let mut count2 = count;
            let st2 = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut size2,
                &mut count2,
                buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W,
            );
            if st2 != 0 {
                return None;
            }
            let items = buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W;
            let mut out = Vec::with_capacity(count2 as usize);
            for i in 0..count2 as usize {
                let item = &*items.add(i);
                let cstatus = item.FmtValue.CStatus;
                // PDH_CSTATUS_VALID_DATA (0) and PDH_CSTATUS_NEW_DATA (1) are valid.
                if cstatus > 1 {
                    continue;
                }
                let name = if item.szName.is_null() {
                    String::new()
                } else {
                    super::util::read_pwstr(item.szName)
                };
                out.push((name, item.FmtValue.Anonymous.doubleValue));
            }
            Some(out)
        }
    }
}
