//! A JSON writer (design-m2-m3 section 3.1): integers, booleans, strings, null, arrays and objects,
//! with the commas placed automatically and every string escaped as RFC 8259 requires.

use core::fmt::Write;

/// A JSON text under construction.
pub(crate) struct Json {
    out: String,
    /// Whether the next value opens its container or follows a key, and so needs no comma.
    fresh: bool,
}

impl Json {
    pub(crate) fn new() -> Json {
        Json { out: String::new(), fresh: true }
    }

    /// The finished text.
    pub(crate) fn finish(self) -> String {
        self.out
    }

    /// Writes the separator a value needs, if any.
    fn begin(&mut self) {
        if !self.fresh {
            self.out.push(',');
        }
        self.fresh = false;
    }

    pub(crate) fn null(&mut self) -> &mut Json {
        self.begin();
        self.out.push_str("null");
        self
    }

    pub(crate) fn bool(&mut self, value: bool) -> &mut Json {
        self.begin();
        self.out.push_str(if value { "true" } else { "false" });
        self
    }

    pub(crate) fn int(&mut self, value: i64) -> &mut Json {
        self.begin();
        let _ = write!(self.out, "{value}");
        self
    }

    pub(crate) fn str(&mut self, value: &str) -> &mut Json {
        self.begin();
        self.quote(value);
        self
    }

    /// A value that is already JSON, written as it is.
    pub(crate) fn raw(&mut self, json: &str) -> &mut Json {
        self.begin();
        self.out.push_str(json);
        self
    }

    /// An array, whose items `items` writes.
    pub(crate) fn array(&mut self, items: impl FnOnce(&mut Json)) -> &mut Json {
        self.container('[', ']', items)
    }

    /// An object, whose fields `fields` writes, each as a key and then its value.
    pub(crate) fn object(&mut self, fields: impl FnOnce(&mut Json)) -> &mut Json {
        self.container('{', '}', fields)
    }

    /// An object field's key; the next value written is the field's value.
    pub(crate) fn key(&mut self, key: &str) -> &mut Json {
        self.begin();
        self.quote(key);
        self.out.push(':');
        self.fresh = true;
        self
    }

    fn container(&mut self, open: char, close: char, inside: impl FnOnce(&mut Json)) -> &mut Json {
        self.begin();
        self.out.push(open);
        self.fresh = true;
        inside(self);
        self.out.push(close);
        self.fresh = false;
        self
    }

    /// Writes `text` as a JSON string: quotes, backslashes and control characters escaped.
    fn quote(&mut self, text: &str) {
        self.out.push('"');
        for ch in text.chars() {
            match ch {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\t' => self.out.push_str("\\t"),
                '\u{8}' => self.out.push_str("\\b"),
                '\u{c}' => self.out.push_str("\\f"),
                c if c < ' ' => {
                    let _ = write!(self.out, "\\u{:04x}", u32::from(c));
                }
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(write: impl FnOnce(&mut Json)) -> String {
        let mut j = Json::new();
        write(&mut j);
        j.finish()
    }

    /// `text` written as a JSON string.
    fn quoted(text: &str) -> String {
        json(|j| {
            j.str(text);
        })
    }

    #[test]
    fn strings_are_escaped_as_rfc_8259_requires() {
        assert_eq!(quoted("a\"b\\c\n\u{1}"), r#""a\"b\\c\n\u0001""#);
        assert_eq!(quoted("\t\r\u{8}\u{c}\u{1f}"), r#""\t\r\b\f\u001f""#);
        assert_eq!(quoted("ε5 – café\u{7f}"), "\"ε5 – café\u{7f}\"", "the rest passes as is");
    }

    #[test]
    fn values_nest_with_commas_only_between_them() {
        let text = json(|j| {
            j.object(|o| {
                o.key("n").int(-3);
                o.key("ok").bool(true);
                o.key("off").bool(false);
                o.key("none").null();
                o.key("list").array(|a| {
                    a.int(1);
                    a.object(|p| {
                        p.key("x").str("y");
                    });
                    a.array(|_| {});
                });
                o.key("empty").object(|_| {});
            });
        });
        assert_eq!(
            text,
            r#"{"n":-3,"ok":true,"off":false,"none":null,"list":[1,{"x":"y"},[]],"empty":{}}"#
        );
    }

    #[test]
    fn finished_json_is_embedded_as_one_value() {
        let text = json(|j| {
            j.object(|o| {
                o.key("ok").raw("[1,2]");
                o.key("events").array(|a| {
                    a.raw(r#"{"type":"view"}"#);
                    a.raw("null");
                });
            });
        });
        assert_eq!(text, r#"{"ok":[1,2],"events":[{"type":"view"},null]}"#);
    }
}
