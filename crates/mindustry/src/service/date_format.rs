// Source: core/src/mindustry/Vars.java
// Source: core/src/mindustry/game/Saves.java
// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/net/CrashHandler.java
//! Locale date formatting uses ICU4X 2.1.1, icu_datetime_data 2.1.2 / CLDR 48.1.0.
//! Jiff 0.2.15 uses the native zoneinfo database or bundled IANA 2026f on Windows.
//! The Java reference is OpenJDK 17+35 Calendar.createCalendar and the platform
//! java_props_md.c FORMAT locale selection; localized text is supplied by ICU,
//! not a language table. Time zone conversion uses the actual system zone.

use icu_calendar::{Gregorian, Iso};
use icu_datetime::{
    DateTimeFormatter, DateTimeFormatterPreferences,
    fieldsets::{YMD, YMDT},
    input::{Date, DateTime, Time},
    pattern::{DateTimePattern, FixedCalendarDateTimeNames},
    preferences::CalendarAlgorithm,
};
use icu_locale::{Locale, LocaleCanonicalizer};
use jiff::{Timestamp, tz::TimeZone};
use std::{error::Error, fmt, sync::RwLock};
use writeable::{TryWriteable, Writeable};

#[derive(Debug)]
pub struct DateFormatError {
    operation: &'static str,
    detail: String,
}

impl DateFormatError {
    fn new(operation: &'static str, error: impl fmt::Display) -> Self {
        Self {
            operation,
            detail: error.to_string(),
        }
    }
}

impl fmt::Display for DateFormatError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{}: {}", self.operation, self.detail)
    }
}

impl Error for DateFormatError {}

// Locale.setDefault affects worker-thread crash reports as well as the client.
static DEFAULT_LOCALE: RwLock<Option<Locale>> = RwLock::new(None);

/// Saves.dateFormat captures its locale and zone once, after Vars.loadSettings.
pub struct SaveDateFormatter {
    zone: TimeZone,
    medium: DateTimeFormatter<YMDT>,
}

impl SaveDateFormatter {
    pub fn new(default_locale: &str, external_bundle: bool) -> Result<Self, DateFormatError> {
        let default = parse_locale(default_locale)?;
        *DEFAULT_LOCALE.write().unwrap() = Some(default.clone());
        // Only the internal bundle calls Locale.setDefault, which also replaces
        // the FORMAT category. The external English bundle leaves it untouched.
        let locale = if external_bundle {
            parse_locale(&native_format_locale()?)?
        } else {
            default
        };
        let mut preferences: DateTimeFormatterPreferences = (&locale).into();
        // Calendar.createCalendar recognizes these three Java calendar types.
        // ICU's locale-preferred Persian/Islamic calendar is not Java's default.
        preferences.calendar_algorithm = Some(match preferences.calendar_algorithm {
            Some(CalendarAlgorithm::Buddhist) => CalendarAlgorithm::Buddhist,
            Some(CalendarAlgorithm::Japanese) => CalendarAlgorithm::Japanese,
            Some(CalendarAlgorithm::Gregory) => CalendarAlgorithm::Gregory,
            _ if locale.id.language.as_str() == "th"
                && locale
                    .id
                    .region
                    .is_some_and(|region| region.as_str() == "TH") =>
            {
                CalendarAlgorithm::Buddhist
            }
            _ => CalendarAlgorithm::Gregory,
        });
        let medium = DateTimeFormatter::try_new(preferences, YMD::medium().with_time_hms())
            .map_err(|error| DateFormatError::new("Loading MEDIUM date/time data", error))?;
        Ok(Self {
            zone: system_zone()?,
            medium,
        })
    }

    /// SimpleDateFormat.getDateTimeInstance(): MEDIUM date and MEDIUM time.
    pub fn format(&self, timestamp_millis: i64) -> Result<String, DateFormatError> {
        let datetime = local_datetime(timestamp_millis, self.zone.clone())?;
        Ok(self.medium.format(&datetime).write_to_string().into_owned())
    }
}

#[cfg(not(target_os = "android"))]
fn system_zone() -> Result<TimeZone, DateFormatError> {
    TimeZone::try_system()
        .map_err(|error| DateFormatError::new("Reading system time zone", error))
}

#[cfg(target_os = "android")]
fn system_zone() -> Result<TimeZone, DateFormatError> {
    // Jiff's system property reader needs API 26. TimeZone.getDefault() also
    // works on API 21-25 and observes the same VM default as SimpleDateFormat.
    let (id, offset_millis) = mindustry_jvm_host::android_time_zone()
        .map_err(|error| DateFormatError::new("Reading Android time zone", error))?;
    if id == "GMT" || id.starts_with("GMT+") || id.starts_with("GMT-") {
        // Java's custom GMT offsets aren't IANA names. Named zones below must
        // retain their daylight-saving transitions at the save's timestamp.
        jiff::tz::Offset::from_seconds(offset_millis / 1000)
            .map(TimeZone::fixed)
            .map_err(|error| DateFormatError::new("Reading Android GMT offset", error))
    } else {
        TimeZone::get(&id)
            .map_err(|error| DateFormatError::new("Loading Android time zone", error))
    }
}

fn local_datetime(timestamp_millis: i64, zone: TimeZone) -> Result<DateTime<Iso>, DateFormatError> {
    let timestamp = Timestamp::from_millisecond(timestamp_millis)
        .map_err(|error| DateFormatError::new("Reading timestamp", error))?;
    let local = timestamp.to_zoned(zone);
    Ok(DateTime {
        date: Date::try_new_iso(local.year() as i32, local.month() as u8, local.day() as u8)
            .map_err(|error| DateFormatError::new("Converting local date", error))?,
        time: Time::try_new(
            local.hour() as u8,
            local.minute() as u8,
            local.second() as u8,
            0,
        )
        .map_err(|error| DateFormatError::new("Converting local time", error))?,
    })
}

fn default_locale() -> Result<Locale, DateFormatError> {
    if let Some(locale) = DEFAULT_LOCALE.read().unwrap().clone() {
        return Ok(locale);
    }
    // Pre-launch crash reports and headless servers haven't loaded a UI bundle.
    #[cfg(target_os = "android")]
    let name = mindustry_jvm_host::android_locale(false)
        .map_err(|error| DateFormatError::new("Reading Android default locale", error))?;
    #[cfg(not(target_os = "android"))]
    let name = native_format_locale()?;
    parse_locale(&name)
}

/// Control.playMap's exact `MMM dd h:mm` pattern, with localized month/digits.
pub fn format_new_save_date(timestamp_millis: i64) -> Result<String, DateFormatError> {
    format_pattern(timestamp_millis, "MMM dd h:mm")
}

/// CrashHandler.createReport: localized month and day period with a 24-hour clock.
pub fn format_crash_date(timestamp_millis: i64) -> Result<String, DateFormatError> {
    format_pattern(timestamp_millis, "MMMM d, yyyy HH:mm:ss a")
}

// Unlike Saves.dateFormat, both SimpleDateFormat calls use Locale.getDefault()
// explicitly and capture the current time zone when they construct the formatter.
fn format_pattern(timestamp_millis: i64, pattern: &str) -> Result<String, DateFormatError> {
    let local = local_datetime(timestamp_millis, system_zone()?)?;
    let date = DateTime {
        date: local.date.to_calendar(Gregorian),
        time: local.time,
    };
    let locale = default_locale()?;
    let pattern = DateTimePattern::try_from_pattern_str(pattern)
        .map_err(|error| DateFormatError::new("Parsing date pattern", error))?;
    let mut names = FixedCalendarDateTimeNames::<Gregorian>::try_new((&locale).into())
        .map_err(|error| DateFormatError::new("Loading date names", error))?;
    names
        .include_for_pattern(&pattern)
        .map_err(|error| DateFormatError::new("Loading date pattern data", error))?;
    names
        .with_pattern_unchecked(&pattern)
        .format(&date)
        .try_write_to_string()
        .map(|text| text.into_owned())
        .map_err(|(error, _)| DateFormatError::new("Formatting date", error))
}

fn parse_locale(name: &str) -> Result<Locale, DateFormatError> {
    // The artificial router language has no CLDR data; Java uses the root locale.
    if name == "router" {
        return Ok(Locale::UNKNOWN);
    }
    let (base, modifier) = name
        .split_once('@')
        .map_or((name, None), |(base, modifier)| (base, Some(modifier)));
    let base = base.split('.').next().unwrap();
    // OpenJDK's Unix platform property initializer explicitly maps C/POSIX to en_US.
    let mut language_tag = if base == "C" || base == "POSIX" {
        "en-US".to_owned()
    } else {
        base.replace('_', "-")
    };
    if let Some(modifier) = modifier {
        if let Some(calendar) = modifier.strip_prefix("calendar=") {
            language_tag.push_str("-u-ca-");
            language_tag.push_str(calendar);
        } else {
            return Err(DateFormatError::new(
                "Reading system FORMAT locale",
                format!("Unsupported POSIX locale modifier: {name}"),
            ));
        }
    }
    let mut locale = Locale::try_from_str(&language_tag)
        .map_err(|error| DateFormatError::new("Parsing date locale", error))?;
    LocaleCanonicalizer::new_common().canonicalize(&mut locale);
    Ok(locale)
}

#[cfg(target_os = "windows")]
fn native_format_locale() -> Result<String, DateFormatError> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(locale_name: *mut u16, locale_name_count: i32) -> i32;
    }
    const LOCALE_NAME_MAX_LENGTH: usize = 85;
    let mut name = [0u16; LOCALE_NAME_MAX_LENGTH];
    // This is the user's regional FORMAT locale, not preferred UI languages.
    let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    if length == 0 {
        return Err(DateFormatError::new(
            "Reading Windows FORMAT locale",
            std::io::Error::last_os_error(),
        ));
    }
    String::from_utf16(&name[..length as usize - 1])
        .map_err(|error| DateFormatError::new("Decoding Windows FORMAT locale", error))
}

#[cfg(target_vendor = "apple")]
fn native_format_locale() -> Result<String, DateFormatError> {
    use std::ffi::c_void;
    #[repr(C)]
    struct CFRange {
        location: isize,
        length: isize,
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFLocaleCopyCurrent() -> *const c_void;
        fn CFLocaleGetIdentifier(locale: *const c_void) -> *const c_void;
        fn CFStringGetLength(string: *const c_void) -> isize;
        fn CFStringGetCharacters(string: *const c_void, range: CFRange, buffer: *mut u16);
        fn CFRelease(value: *const c_void);
    }
    let locale = unsafe { CFLocaleCopyCurrent() };
    if locale.is_null() {
        return Err(DateFormatError::new(
            "Reading Apple FORMAT locale",
            "CFLocaleCopyCurrent returned null",
        ));
    }
    let identifier = unsafe { CFLocaleGetIdentifier(locale) };
    let length = unsafe { CFStringGetLength(identifier) };
    let mut name = vec![0u16; length as usize];
    unsafe {
        CFStringGetCharacters(
            identifier,
            CFRange {
                location: 0,
                length,
            },
            name.as_mut_ptr(),
        );
        CFRelease(locale);
    }
    String::from_utf16(&name)
        .map_err(|error| DateFormatError::new("Decoding Apple FORMAT locale", error))
}

#[cfg(all(unix, not(target_vendor = "apple"), not(target_os = "android")))]
fn native_format_locale() -> Result<String, DateFormatError> {
    // OpenJDK java_props_md.c uses LC_CTYPE for FORMAT, LC_MESSAGES for DISPLAY.
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        match std::env::var(key) {
            Ok(value) if !value.is_empty() => return Ok(value),
            Ok(_) | Err(std::env::VarError::NotPresent) => {}
            Err(error) => return Err(DateFormatError::new("Reading POSIX FORMAT locale", error)),
        }
    }
    Ok("C".into())
}

#[cfg(target_os = "android")]
fn native_format_locale() -> Result<String, DateFormatError> {
    mindustry_jvm_host::android_locale(true)
        .map_err(|error| DateFormatError::new("Reading Android FORMAT locale", error))
}
