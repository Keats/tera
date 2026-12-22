use std::borrow::Cow;
use std::sync::Arc;

use crate::value::ValueInner;
use crate::{HashMap, Value};

/// What a for loop iterates on.
/// We work with indices in those values later.
#[derive(Debug)]
enum LoopSource {
    Array(Arc<Vec<Value>>),
    /// All entries already converted
    Map(Vec<(Value, Value)>),
    /// Handles both normal str and graphemes
    Str {
        content: Arc<str>,
        /// Byte ranges into `content`
        ranges: Vec<(usize, usize)>,
    },
    Bytes(Arc<Vec<u8>>),
}

impl LoopSource {
    fn new(container: Value) -> Self {
        match container.inner {
            ValueInner::Array(arr) => Self::Array(arr),
            ValueInner::Map(map) => Self::Map(
                map.iter()
                    .map(|(k, v)| (k.clone().into(), v.clone()))
                    .collect(),
            ),
            ValueInner::String(s) => {
                let content = s.to_arc_str();
                #[cfg(feature = "unicode")]
                let ranges = {
                    use unicode_segmentation::UnicodeSegmentation;
                    content
                        .grapheme_indices(true)
                        .map(|(start, g)| (start, start + g.len()))
                        .collect()
                };
                #[cfg(not(feature = "unicode"))]
                let ranges = content
                    .char_indices()
                    .map(|(start, c)| (start, start + c.len_utf8()))
                    .collect();
                Self::Str { content, ranges }
            }
            ValueInner::Bytes(bytes) => Self::Bytes(bytes),
            _ => unreachable!("iteration requires an iterable value"),
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Array(arr) => arr.len(),
            Self::Map(pairs) => pairs.len(),
            Self::Str { ranges, .. } => ranges.len(),
            Self::Bytes(bytes) => bytes.len(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct ForLoop<'a> {
    source: LoopSource,
    /// How many items we have seen so far, which is also the 1-based loop.index
    index: usize,
    length: usize,
    pub(crate) end_ip: usize,
    /// The names are borrowed from the chunk being run so we don't allocate them on every loop
    pub(crate) context: HashMap<&'a str, Value>,
    value_name: &'a str,
    key_name: Option<&'a str>,
    /// The current item, only used when iterating on strings and bytes
    current: Value,
    /// List comprehension are desugared to for loops but we don't expose inner loop.* vars
    is_comprehension: bool,
}

impl<'a> ForLoop<'a> {
    pub(crate) fn new(container: Value, is_comprehension: bool) -> Self {
        let source = LoopSource::new(container);
        Self {
            length: source.len(),
            source,
            index: 0,
            end_ip: 0,
            context: HashMap::new(),
            value_name: "", // Will be set by store_local
            key_name: None,
            current: Value::undefined(),
            is_comprehension,
        }
    }

    pub(crate) fn store_local(&mut self, name: &'a str) {
        if self.key_name.is_none() && !self.value_name.is_empty() {
            // Second call - this is the key name
            self.key_name = Some(name);
        } else {
            // First call - this is the value name
            self.value_name = name;
        }
    }

    #[inline]
    pub(crate) fn advance(&mut self) -> bool {
        if self.index == self.length {
            return false;
        }
        if !self.context.is_empty() {
            self.context.clear();
        }
        if !matches!(self.source, LoopSource::Array(_) | LoopSource::Map(_)) {
            self.build_current();
        }
        self.index += 1;
        true
    }

    fn build_current(&mut self) {
        self.current = match &self.source {
            LoopSource::Str { content, ranges } => {
                let (start, end) = ranges[self.index];
                Value::from(&content[start..end])
            }
            LoopSource::Bytes(bytes) => Value::from(bytes[self.index] as u64),
            LoopSource::Array(_) | LoopSource::Map(_) => return,
        };
    }

    #[inline]
    fn value(&self) -> &Value {
        match &self.source {
            LoopSource::Array(arr) => &arr[self.index - 1],
            LoopSource::Map(pairs) => &pairs[self.index - 1].1,
            _ => &self.current,
        }
    }

    #[inline]
    fn key(&self) -> Option<&Value> {
        match &self.source {
            LoopSource::Map(pairs) => Some(&pairs[self.index - 1].0),
            _ => None,
        }
    }

    pub(crate) fn iterated(&self) -> bool {
        self.index != 0
    }

    pub(crate) fn store(&mut self, name: &'a str, value: Value) {
        self.context.insert(name, value);
    }

    #[inline]
    pub(crate) fn get(&self, name: &str) -> Option<Cow<'_, Value>> {
        // Special casing the loop variable
        let value = match name {
            "__tera_loop_index" if !self.is_comprehension => Value::from(self.index as u64),
            "__tera_loop_index0" if !self.is_comprehension => Value::from((self.index - 1) as u64),
            "__tera_loop_first" if !self.is_comprehension => Value::from(self.index == 1),
            "__tera_loop_last" if !self.is_comprehension => Value::from(self.index == self.length),
            "__tera_loop_length" if !self.is_comprehension => Value::from(self.length as u64),
            _ => {
                if !self.context.is_empty()
                    && let Some(v) = self.context.get(name)
                {
                    return Some(Cow::Borrowed(v));
                }
                if self.value_name == name {
                    return Some(Cow::Borrowed(self.value()));
                }
                if self.key_name == Some(name) {
                    return self.key().map(Cow::Borrowed);
                }
                return None;
            }
        };
        Some(Cow::Owned(value))
    }
}
