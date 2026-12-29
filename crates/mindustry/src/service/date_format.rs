// Source: core/src/mindustry/game/Saves.java
// Source: core/src/mindustry/core/Control.java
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
use icu_locale::Locale;
use jiff::{Timestamp, tz::TimeZone};
use std::{cell::RefCell, error::Error, fmt};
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

struct SystemDateFormatter {
    zone: TimeZone,
    medium: DateTimeFormatter<YMDT>,
    new_save_names: FixedCalendarDateTimeNames<Gregorian>,
    new_save_pattern: DateTimePattern,
}

impl SystemDateFormatter {
    fn new() -> Result<Self, DateFormatError> {
        let locale = system_format_locale()?;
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
        let new_save_pattern = DateTimePattern::try_from_pattern_str("MMM dd h:mm")
            .map_err(|error| DateFormatError::new("Parsing new-save date pattern", error))?;
        let mut new_save_names = FixedCalendarDateTimeNames::<Gregorian>::try_new(preferences)
            .map_err(|error| DateFormatError::new("Loading new-save date names", error))?;
        new_save_names
            .include_for_pattern(&new_save_pattern)
            .map_err(|error| DateFormatError::new("Loading new-save date pattern data", error))?;
        Ok(Self {
            zone: TimeZone::try_system()
                .map_err(|error| DateFormatError::new("Reading system time zone", error))?,
            medium,
            new_save_names,
            new_save_pattern,
        })
    }

    fn datetime(&self, timestamp_millis: i64) -> Result<DateTime<Iso>, DateFormatError> {
        let timestamp = Timestamp::from_millisecond(timestamp_millis)
            .map_err(|error| DateFormatError::new("Reading save timestamp", error))?;
        let local = timestamp.to_zoned(self.zone.clone());
        Ok(DateTime {
            date: Date::try_new_iso(local.year() as i32, local.month() as u8, local.day() as u8)
                .map_err(|error| DateFormatError::new("Converting local save date", error))?,
            time: Time::try_new(
                local.hour() as u8,
                local.minute() as u8,
                local.second() as u8,
                0,
            )
            .map_err(|error| DateFormatError::new("Converting local save time", error))?,
        })
    }

    fn save_date(&self, timestamp_millis: i64) -> Result<String, DateFormatError> {
        let datetime = self.datetime(timestamp_millis)?;
        Ok(self.medium.format(&datetime).write_to_string().into_owned())
    }

    fn new_save_date(&self, timestamp_millis: i64) -> Result<String, DateFormatError> {
        let datetime = self.datetime(timestamp_millis)?;
        // Java's Gregorian, Buddhist and Japanese calendars share these fields;
        // the source pattern contains no year or era.
        let datetime = DateTime {
            date: datetime.date.to_calendar(Gregorian),
            time: datetime.time,
        };
        self.new_save_names
            .with_pattern_unchecked(&self.new_save_pattern)
            .format(&datetime)
            .try_write_to_string()
            .map(|text| text.into_owned())
            .map_err(|(error, _)| DateFormatError::new("Formatting new-save date", error))
    }
}

thread_local! {
    // Saves.dateFormat is initialized once with the runtime's default locale/zone.
    static FORMATTER: RefCell<Option<SystemDateFormatter>> = const { RefCell::new(None) };
}

fn with_formatter(
    format: impl FnOnce(&SystemDateFormatter) -> Result<String, DateFormatError>,
) -> Result<String, DateFormatError> {
    FORMATTER.with(|formatter| {
        let mut formatter = formatter.borrow_mut();
        if formatter.is_none() {
            *formatter = Some(SystemDateFormatter::new()?);
        }
        format(formatter.as_ref().unwrap())
    })
}

/// SimpleDateFormat.getDateTimeInstance(): MEDIUM date and MEDIUM time.
pub fn format_save_date(timestamp_millis: i64) -> Result<String, DateFormatError> {
    with_formatter(|formatter| formatter.save_date(timestamp_millis))
}

/// Control.playMap's exact `MMM dd h:mm` pattern, with localized month/digits.
pub fn format_new_save_date(timestamp_millis: i64) -> Result<String, DateFormatError> {
    // Control constructs a new SimpleDateFormat with current defaults for each save.
    SystemDateFormatter::new()?.new_save_date(timestamp_millis)
}

/// CrashHandler.createReport: localized month and day period with a 24-hour clock.
pub fn format_crash_date(timestamp_millis: i64) -> Result<String, DateFormatError> {
    let local = SystemDateFormatter::new()?.datetime(timestamp_millis)?;
    let date = DateTime {
        date: local.date.to_calendar(Gregorian),
        time: local.time,
    };
    let locale = system_format_locale()?;
    let pattern = DateTimePattern::try_from_pattern_str("MMMM d, yyyy HH:mm:ss a")
        .map_err(|error| DateFormatError::new("Parsing crash date pattern", error))?;
    let mut names = FixedCalendarDateTimeNames::<Gregorian>::try_new((&locale).into())
        .map_err(|error| DateFormatError::new("Loading crash date names", error))?;
    names
        .include_for_pattern(&pattern)
        .map_err(|error| DateFormatError::new("Loading crash date pattern data", error))?;
    names
        .with_pattern_unchecked(&pattern)
        .format(&date)
        .try_write_to_string()
        .map(|text| text.into_owned())
        .map_err(|(error, _)| DateFormatError::new("Formatting crash date", error))
}

fn system_format_locale() -> Result<Locale, DateFormatError> {
    let name = native_format_locale()?;
    let (base, modifier) = name
        .split_once('@')
        .map_or((name.as_str(), None), |(base, modifier)| {
            (base, Some(modifier))
        });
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
    Locale::try_from_str(&language_tag)
        .map_err(|error| DateFormatError::new("Parsing system FORMAT locale", error))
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
    Err(DateFormatError::new(
        "Reading Android FORMAT locale",
        "The Android Locale.getDefault(FORMAT) runtime provider is not connected",
    ))
}
