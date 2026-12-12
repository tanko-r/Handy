use libloading::Library;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::ptr::NonNull;

type Create = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *mut c_void;
type Destroy = unsafe extern "C" fn(*mut c_void);
type Run = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    *const c_char,
    u32,
    *mut c_char,
    usize,
    *mut c_char,
    usize,
) -> i32;

type RunPrompt = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    u32,
    *mut c_char,
    usize,
    *mut c_char,
    usize,
) -> i32;

pub struct Formatter {
    handle: NonNull<c_void>,
    run: Run,
    run_prompt: Option<RunPrompt>,
    destroy: Destroy,
    _library: Library,
}

// The handle is exclusively owned. Callers serialize access through &mut self.
unsafe impl Send for Formatter {}

fn message(buffer: &[c_char]) -> String {
    // Every native error path writes a bounded, null-terminated string.
    unsafe { CStr::from_ptr(buffer.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

impl Formatter {
    pub fn load(library_path: &Path, model_path: &Path) -> Result<Self, String> {
        if !model_path.is_file() {
            return Err("The selected local formatting model is missing".into());
        }
        let path = CString::new(model_path.to_string_lossy().as_bytes())
            .map_err(|_| "Invalid formatting model path")?;
        let mut error = [0 as c_char; 1024];
        // The library is loaded from the app's fixed resource directory. It
        // stays alive until after its handle is destroyed.
        unsafe {
            let library = Library::new(library_path).map_err(|e| e.to_string())?;
            let abi = library
                .get::<unsafe extern "C" fn() -> u32>(b"handy_formatter_abi\0")
                .map_err(|e| e.to_string())?;
            if !matches!(abi(), 1 | 2) {
                return Err("Unsupported local formatter ABI".into());
            }
            let create = *library
                .get::<Create>(b"handy_formatter_create\0")
                .map_err(|e| e.to_string())?;
            let run = *library
                .get::<Run>(b"handy_formatter_run\0")
                .map_err(|e| e.to_string())?;
            let run_prompt = library
                .get::<RunPrompt>(b"handy_formatter_run_prompt\0")
                .ok()
                .map(|symbol| *symbol);
            let destroy = *library
                .get::<Destroy>(b"handy_formatter_destroy\0")
                .map_err(|e| e.to_string())?;
            let handle = NonNull::new(create(path.as_ptr(), error.as_mut_ptr(), error.len()))
                .ok_or_else(|| message(&error))?;
            Ok(Self {
                handle,
                run,
                run_prompt,
                destroy,
                _library: library,
            })
        }
    }

    /// Exact model-specific wire prompt, without a generic system wrapper.
    pub fn format_prompt(&mut self, prompt: &str, timeout_ms: u32) -> Result<String, String> {
        let run = self
            .run_prompt
            .ok_or("This model needs the updated resources/formatter/handy_formatter.dll")?;
        let prompt = CString::new(prompt).map_err(|_| "Prompt contains a null byte")?;
        let mut output = vec![0u8; 32768];
        let mut error = [0 as c_char; 1024];
        let size = unsafe {
            run(
                self.handle.as_ptr(),
                prompt.as_ptr(),
                timeout_ms,
                output.as_mut_ptr().cast(),
                output.len(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        decode_output(size, output, &error)
    }

    pub fn format(
        &mut self,
        instruction: &str,
        transcript: &str,
        timeout_ms: u32,
    ) -> Result<String, String> {
        if transcript.trim().is_empty() {
            return Ok(String::new());
        }
        let instruction =
            CString::new(instruction).map_err(|_| "Instruction contains a null byte")?;
        let transcript = CString::new(transcript).map_err(|_| "Transcript contains a null byte")?;
        let mut output = vec![0u8; 32768];
        let mut error = [0 as c_char; 1024];
        let size = unsafe {
            (self.run)(
                self.handle.as_ptr(),
                instruction.as_ptr(),
                transcript.as_ptr(),
                timeout_ms,
                output.as_mut_ptr().cast(),
                output.len(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        decode_output(size, output, &error)
    }
}

impl Drop for Formatter {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.handle.as_ptr()) }
    }
}

fn decode_output(size: i32, mut output: Vec<u8>, error: &[c_char]) -> Result<String, String> {
    if size < 0 {
        return Err(message(error));
    }
    output.truncate(size as usize);
    let text = String::from_utf8(output).map_err(|_| "Formatter returned invalid UTF-8")?;
    let text = text.trim();
    if text.is_empty() || text.contains("<think>") || text.contains("<|im_") {
        return Err("Formatter returned an unusable response".into());
    }
    Ok(text.to_owned())
}
