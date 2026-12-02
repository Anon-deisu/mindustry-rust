// Source: Arc/arc-core/src/arc/util/Strings.java
use crate::arc::graphics::colors::Colors;

/// Removes recognized Arc color markup. Unknown named tags and malformed hex
/// tags remain text, and each '[' of an escaped opening is processed separately.
pub fn strip_colors(value: &str) -> String {
    strip_colors_with(value, |name| Colors::get(name).is_some())
}

pub fn strip_colors_with(value: &str, named_color_exists: impl Fn(&str) -> bool) -> String {
    let mut result = String::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        let character = value[index..].chars().next().unwrap();
        if character == '[' {
            if let Some(length) = parse_color_markup(value, index + 1, &named_color_exists) {
                index += length + 2;
                continue;
            }
        }
        result.push(character);
        index += character.len_utf8();
    }
    result
}

fn parse_color_markup(value: &str, start: usize, named_color_exists: &impl Fn(&str) -> bool) -> Option<usize> {
    let bytes = value.as_bytes();
    if start >= bytes.len() { return None; }
    match bytes[start] {
        b'#' => {
            for index in start + 1..bytes.len() {
                let character = bytes[index];
                if character == b']' {
                    return (index >= start + 2 && index <= start + 9).then_some(index - start);
                }
                if !character.is_ascii_hexdigit() { return None; }
            }
            None
        }
        b'[' => None,
        b']' => Some(0),
        _ => {
            let relative_end = value[start..].find(']')?;
            named_color_exists(&value[start..start + relative_end]).then_some(relative_end)
        }
    }
}

pub fn strip_glyphs(value: &str) -> String {
    value.chars().filter(|character| !('\u{e000}'..='\u{f8ff}').contains(character)).collect()
}

/// Arc Strings.parseInt; invalid syntax or Java integer overflow returns the supplied default.
pub fn parse_int(value: &str, default: i32) -> i32 {
    parse_int_radix(value,10,default)
}
pub fn parse_int_radix(value:&str,radix:i32,default:i32)->i32{
    let units:Vec<u16>=value.encode_utf16().collect();
    let result=parse_integer_units(&units,radix,i32::MIN as i64,i32::MAX as i64);
    result.map_or(default,|value|value as i32)
}
pub fn parse_long(value:&str,default:i64)->i64{parse_long_radix(value,10,default)}
pub fn parse_long_radix(value:&str,radix:i32,default:i64)->i64{
    parse_integer_units(&value.encode_utf16().collect::<Vec<_>>(),radix,i64::MIN,i64::MAX).unwrap_or(default)
}
fn parse_integer_units(units:&[u16],radix:i32,minimum:i64,maximum:i64)->Option<i64>{
    if units.is_empty(){return None;}
    let(mut index,mut negative,mut limit)=(0,false,-maximum);
    if units[0]<b'0' as u16{
        if units[0]==b'-' as u16{negative=true;limit=minimum;}else if units[0]!=b'+' as u16{return None;}
        if units.len()==1{return None;}index+=1;
    }
    let multiply_minimum=limit/radix as i64;
    let mut result=0i64;
    while index<units.len(){
        let digit=character_digit(units[index],radix)? as i64;index+=1;
        if result<multiply_minimum{return None;}
        result*=radix as i64;
        if result<limit+digit{return None;}
        result-=digit;
    }
    Some(if negative{result}else{-result})
}
/// Java Character.digit(char, radix): UTF-16 surrogate units are not code points.
fn character_digit(unit:u16,radix:i32)->Option<i32>{
    let code=unit as u32;
    let digit=match unit{
        0x0041..=0x005a=>Some((unit-0x0041)as i32+10),
        0x0061..=0x007a=>Some((unit-0x0061)as i32+10),
        0xff21..=0xff3a=>Some((unit-0xff21)as i32+10),
        0xff41..=0xff5a=>Some((unit-0xff41)as i32+10),
        _=>[0x0030,0x0660,0x06f0,0x07c0,0x0966,0x09e6,0x0a66,0x0ae6,0x0b66,0x0be6,0x0c66,0x0ce6,0x0d66,0x0de6,0x0e50,0x0ed0,0x0f20,0x1040,0x1090,0x17e0,0x1810,0x1946,0x19d0,0x1a80,0x1a90,0x1b50,0x1bb0,0x1c40,0x1c50,0xa620,0xa8d0,0xa900,0xa9d0,0xa9f0,0xaa50,0xabf0,0xff10]
            .into_iter().find(|&zero|code>=zero&&code<=zero+9).map(|zero|(code-zero)as i32),
    };
    digit.filter(|&digit|(2..=36).contains(&radix)&&digit<radix)
}

pub fn parse_float(value:&str,default:f32)->f32{parse_double(value,f64::from(default))as f32}
pub fn parse_double(value:&str,default:f64)->f64{
    let units:Vec<u16>=value.encode_utf16().collect();let length=units.len();
    if length==0{return default;}
    let(mut sign,mut start,mut end)=(1.0,0,length);
    if matches!(units[length-1],0x46|0x66|0x2e){end-=1;}
    if units[0]==b'+' as u16{start=1;}
    if units[0]==b'-' as u16{start=1;sign=-1.0;}
    if start>=end{return default;}
    let(mut dot,mut exponent_index,mut dots,mut exponents)=(None,None,0,0);
    for index in start..end{
        if units[index]==b'.' as u16{dot=Some(index);dots+=1;}
        if units[index]==b'e' as u16||units[index]==b'E' as u16{exponent_index=Some(index);exponents+=1;}
    }
    if dots>1||exponents>1{return default;}
    if let(Some(dot),Some(exponent))=(dot,exponent_index){if dot>exponent{return default;}}
    let mantissa_end=exponent_index.unwrap_or(end);
    let parse=|start:usize,end:usize|parse_integer_units(&units[start..end],10,i64::MIN,i64::MAX).unwrap_or(i64::MIN);
    let exponent=if let Some(index)=exponent_index{
        if index+1>=end{return default;}let value=parse(index+1,end);if value==i64::MIN{return default;}value
    }else{0};
    if let Some(dot)=dot{
        let whole=if start==dot{0}else{parse(start,dot)};
        if whole==i64::MIN||whole<0{return default;}
        let digits=mantissa_end-(dot+1);
        if digits==0{return whole as f64*10f64.powf(exponent as f64)*sign;}
        let used=digits.min(18);let decimal=parse(dot+1,dot+1+used);
        if decimal<0{return default;}
        for &unit in &units[dot+1+used..mantissa_end]{if unit<b'0' as u16||unit>b'9' as u16{return default;}}
        let power=10f64.powf(used as f64);let integer_power=power as i64;
        let mantissa=if whole<=(i64::MAX-decimal)/integer_power{(whole*integer_power+decimal)as f64/power}else{whole as f64+decimal as f64/power};
        return mantissa*10f64.powf(exponent as f64)*sign;
    }
    if let Some(index)=exponent_index{
        let whole=parse(start,index);if whole==i64::MIN{return default;}return whole as f64*10f64.powf(exponent as f64)*sign;
    }
    let result=parse(start,end);if result==i64::MIN{default}else{result as f64*sign}
}
