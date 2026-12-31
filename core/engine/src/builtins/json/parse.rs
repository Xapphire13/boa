//! Making values of JSON text.

use rustc_hash::FxHashMap;

use crate::builtins::Array;
use crate::{
    Context, JsObject, JsStr, JsString, JsValue,
    property::{PropertyDescriptor, PropertyKey},
    string::JsStrVariant,
};

/// How deeply arrays and objects can be nested.
const MAX_DEPTH: usize = 1000;

/// `text` isn't JSON, or it's nested too deeply.
#[derive(Debug)]
pub(super) struct NotJson;

/// The value that `text` is the JSON of.
pub(super) fn parse(text: &JsString, context: &Context) -> Result<JsValue, NotJson> {
    match text.variant() {
        JsStrVariant::Latin1(text) => JsonParser::new(text, context).parse(),
        JsStrVariant::Utf16(text) => JsonParser::new(text, context).parse(),
    }
}

/// What a string is stored as.
trait CodeUnit: Copy + Eq + std::hash::Hash {
    fn code(self) -> u16;

    /// The string of `units`.
    fn string(units: &[Self]) -> JsString;
}

impl CodeUnit for u8 {
    fn code(self) -> u16 {
        self.into()
    }

    fn string(units: &[Self]) -> JsString {
        JsStr::latin1(units).into()
    }
}

impl CodeUnit for u16 {
    fn code(self) -> u16 {
        self
    }

    fn string(units: &[Self]) -> JsString {
        // Most strings fit in half the space, even if others in the text don't.
        let narrow: Option<Vec<u8>> = units.iter().map(|&unit| unit.try_into().ok()).collect();
        match narrow {
            Some(units) => JsStr::latin1(&units).into(),
            None => JsStr::utf16(units).into(),
        }
    }
}

struct JsonParser<'a, U> {
    text: &'a [U],
    at: usize,
    depth: usize,
    /// The keys there were, by how they're written. Most come again and again.
    keys: FxHashMap<&'a [U], PropertyKey>,
    /// The properties of the objects that are being read, the innermost's last.
    properties: Vec<(PropertyKey, JsValue)>,
    context: &'a Context,
}

impl<'a, U: CodeUnit> JsonParser<'a, U> {
    fn new(text: &'a [U], context: &'a Context) -> Self {
        Self {
            text,
            at: 0,
            depth: 0,
            keys: FxHashMap::default(),
            properties: Vec::new(),
            context,
        }
    }

    fn parse(mut self) -> Result<JsValue, NotJson> {
        let value = self.value()?;
        self.skip_space();
        if self.at < self.text.len() {
            return Err(NotJson);
        }
        Ok(value)
    }

    /// The next code unit, or 0 at the end, which is never valid outside of strings.
    fn peek(&self) -> u16 {
        self.text.get(self.at).map_or(0, |unit| unit.code())
    }

    /// Whether `c` is right next.
    fn is_next(&self, c: u8) -> bool {
        self.peek() == u16::from(c)
    }

    fn skip_space(&mut self) {
        while let 0x20 | 0x09 | 0x0A | 0x0D = self.peek() {
            self.at += 1;
        }
    }

    /// Goes past `c` if it's next, after any space.
    fn eat(&mut self, c: u8) -> bool {
        self.skip_space();
        let is_next = self.is_next(c);
        self.at += usize::from(is_next);
        is_next
    }

    fn expect(&mut self, c: u8) -> Result<(), NotJson> {
        if self.eat(c) { Ok(()) } else { Err(NotJson) }
    }

    fn value(&mut self) -> Result<JsValue, NotJson> {
        self.skip_space();
        let start = self.at;
        self.at += 1;
        match self.text.get(start).map(|unit| u8::try_from(unit.code())) {
            Some(Ok(b'"')) => Ok(self.string()?.1.into()),
            Some(Ok(b'{')) => self.nested(Self::object),
            Some(Ok(b'[')) => self.nested(Self::array),
            Some(Ok(b't')) => self.word(b"rue", true.into()),
            Some(Ok(b'f')) => self.word(b"alse", false.into()),
            Some(Ok(b'n')) => self.word(b"ull", JsValue::null()),
            Some(Ok(b'-' | b'0'..=b'9')) => {
                self.at = start;
                self.number()
            }
            _ => Err(NotJson),
        }
    }

    /// `value`, if what follows is `rest`.
    fn word(&mut self, rest: &[u8], value: JsValue) -> Result<JsValue, NotJson> {
        for &c in rest {
            if !self.is_next(c) {
                return Err(NotJson);
            }
            self.at += 1;
        }
        Ok(value)
    }

    fn nested(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<JsValue, NotJson>,
    ) -> Result<JsValue, NotJson> {
        if self.depth == MAX_DEPTH {
            return Err(NotJson);
        }
        self.depth += 1;
        let value = read(self)?;
        self.depth -= 1;
        Ok(value)
    }

    /// An array, from after its bracket.
    fn array(&mut self) -> Result<JsValue, NotJson> {
        let mut elements = Vec::new();
        if !self.eat(b']') {
            loop {
                elements.push(self.value()?);
                if !self.eat(b',') {
                    break;
                }
            }
            self.expect(b']')?;
        }
        Ok(Array::create_array_from_list(elements, self.context).into())
    }

    /// An object, from after its brace.
    fn object(&mut self) -> Result<JsValue, NotJson> {
        let first = self.properties.len();
        if !self.eat(b'}') {
            loop {
                self.expect(b'"')?;
                let key = self.key()?;
                self.expect(b':')?;
                let value = self.value()?;
                self.properties.push((key, value));
                if !self.eat(b',') {
                    break;
                }
            }
            self.expect(b'}')?;
        }
        let object = JsObject::with_object_proto(self.context.intrinsics());
        let mut borrowed = object.borrow_mut();
        for (key, value) in self.properties.drain(first..) {
            let property = PropertyDescriptor::builder()
                .value(value)
                .writable(true)
                .enumerable(true)
                .configurable(true);
            // One that comes twice has the place of the first, and the value of the last.
            borrowed.insert(key, property);
        }
        drop(borrowed);
        Ok(object.into())
    }

    /// A property's key, from after its quotation mark.
    fn key(&mut self) -> Result<PropertyKey, NotJson> {
        let mut end = self.at;
        while (self.text.get(end)).is_some_and(|unit| unit.code() != u16::from(b'"')) {
            end += 1;
        }
        // If there's a `\"` in it, this is only its start, which ends in the `\`, so it
        // can't be a whole one that was read before.
        if let Some(key) = self.keys.get(&self.text[self.at..end]) {
            self.at = end + 1;
            return Ok(key.clone());
        }
        let (written, key) = self.string()?;
        let key = PropertyKey::from(key);
        self.keys.insert(written, key.clone());
        Ok(key)
    }

    /// A string, from after its quotation mark, and how it's written.
    fn string(&mut self) -> Result<(&'a [U], JsString), NotJson> {
        let start = self.at;
        // Only what has escapes needs a copy to put together.
        let mut decoded: Option<Vec<u16>> = None;
        loop {
            let unit = self.text.get(self.at).ok_or(NotJson)?.code();
            self.at += 1;
            let unit = match unit {
                0x22 => break,
                0..0x20 => return Err(NotJson),
                0x5C => {
                    let before = &self.text[start..self.at - 1];
                    decoded.get_or_insert_with(|| before.iter().map(|unit| unit.code()).collect());
                    self.escape()?
                }
                unit => unit,
            };
            if let Some(decoded) = &mut decoded {
                decoded.push(unit);
            }
        }
        let written = &self.text[start..self.at - 1];
        let string = match decoded {
            Some(units) => u16::string(&units),
            None => U::string(written),
        };
        Ok((written, string))
    }

    /// What an escape stands for, from after its backslash.
    fn escape(&mut self) -> Result<u16, NotJson> {
        let unit = self.text.get(self.at).ok_or(NotJson)?.code();
        self.at += 1;
        Ok(match u8::try_from(unit).map_err(|_| NotJson)? {
            c @ (b'"' | b'\\' | b'/') => c.into(),
            b'b' => 0x08,
            b'f' => 0x0C,
            b'n' => 0x0A,
            b'r' => 0x0D,
            b't' => 0x09,
            b'u' => {
                let mut code = 0;
                for _ in 0..4 {
                    let digit = char::from_u32(self.peek().into()).and_then(|c| c.to_digit(16));
                    code = code << 4 | digit.ok_or(NotJson)? as u16;
                    self.at += 1;
                }
                code
            }
            _ => return Err(NotJson),
        })
    }

    fn number(&mut self) -> Result<JsValue, NotJson> {
        let start = self.at;
        let is_negative = self.is_next(b'-');
        self.at += usize::from(is_negative);
        let first = self.at;
        let count = self.digits()?;
        if count > 1 && self.text[first].code() == u16::from(b'0') {
            return Err(NotJson);
        }
        let mut is_integer = true;
        if self.is_next(b'.') {
            is_integer = false;
            self.at += 1;
            self.digits()?;
        }
        if self.is_next(b'e') || self.is_next(b'E') {
            is_integer = false;
            self.at += 1;
            if self.is_next(b'+') || self.is_next(b'-') {
                self.at += 1;
            }
            self.digits()?;
        }
        let written = &self.text[start..self.at];
        // These all fit.
        if is_integer && count < 10 {
            let digits = self.text[first..self.at].iter();
            let number = digits.fold(0, |n, unit| n * 10 + i32::from(unit.code() - 0x30));
            if !is_negative {
                return Ok(number.into());
            }
            if number != 0 {
                return Ok((-number).into());
            }
        }
        let written: String = written
            .iter()
            .map(|unit| unit.code() as u8 as char)
            .collect();
        written
            .parse::<f64>()
            .map(JsValue::from)
            .map_err(|_| NotJson)
    }

    /// Goes past at least one digit, and says how many there were.
    fn digits(&mut self) -> Result<usize, NotJson> {
        let start = self.at;
        while (0x30..0x3A).contains(&self.peek()) {
            self.at += 1;
        }
        if self.at == start {
            return Err(NotJson);
        }
        Ok(self.at - start)
    }
}
