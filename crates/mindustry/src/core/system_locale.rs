// Source: core/src/mindustry/Vars.java (Locale.getDefault)
// Platform locale query shared by the desktop and headless launchers.
pub fn system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultLocaleName(name: *mut u16, length: i32) -> i32;
        }
        let mut name = [0u16; 85];
        let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16(&name[..(length - 1) as usize])
            .unwrap()
            .replace('-', "_")
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("LANG")
            .unwrap_or_else(|_| "en".into())
            .split('.')
            .next()
            .unwrap()
            .replace('-', "_")
    }
}

