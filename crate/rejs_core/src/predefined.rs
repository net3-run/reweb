//! Compile-time fixed atoms.
//!
//! Fixed ids occupy `0..PREDEFINED_COUNT` and are split into two adjacent
//! segments: builtin string names first, then the well-known symbols. The
//! string segment is looked up through a compile-time perfect hash table, so
//! interning a builtin name never allocates and never enters the runtime
//! table. Symbols are never reachable from [`string_atom`], keeping the
//! `Symbol.iterator` namespace apart from the string of the same text.

use phf::{Map, phf_map};

use crate::atom::{AtomId, AtomKind};

/// Checks that a segment declares ids `base..base + len` in order.
///
/// Evaluating this at compile time keeps [`name_of`]'s position mapping and the
/// perfect-hash values in lockstep.
const fn check_id_sequence(id_li: &[u32], base: u32) {
  let mut index = 0;
  while index < id_li.len() {
    assert!(id_li[index] == base + index as u32);
    index += 1;
  }
}

/// Declares one fixed segment and its perfect-hash lookup table.
macro_rules! fixed_segment {
  ($map:ident, $text:ident, $id_li:ident, $( $id:literal => $name:literal, )*) => {
    /// Fixed names, indexed by the low bits of an [`AtomId`].
    const $text: &[&str] = &[$( $name, )*];

    /// Declared ids, checked against the array position at compile time.
    const $id_li: &[u32] = &[$( $id, )*];
    const _: () = check_id_sequence($id_li, 0);

    /// Perfect hash from text to fixed id.
    static $map: Map<&'static str, u32> = phf_map! {
      $( $name => $id, )*
    };
  };
}

fixed_segment! {
  STRING_MAP, PREDEFINED_STRING_LI, PREDEFINED_STRING_ID_LI,
  0 => "length",
  1 => "name",
  2 => "prototype",
  3 => "constructor",
  4 => "message",
  5 => "stack",
  6 => "cause",
  7 => "errors",
  8 => "error",
  9 => "value",
  10 => "writable",
  11 => "enumerable",
  12 => "configurable",
  13 => "get",
  14 => "set",
  15 => "then",
  16 => "resolve",
  17 => "reject",
  18 => "promise",
  19 => "status",
  20 => "reason",
  21 => "done",
  22 => "next",
  23 => "return",
  24 => "throw",
  25 => "valueOf",
  26 => "toString",
  27 => "toLocaleString",
  28 => "toJSON",
  29 => "toISOString",
  30 => "toPrimitive",
  31 => "arguments",
  32 => "caller",
  33 => "callee",
  34 => "call",
  35 => "apply",
  36 => "bind",
  37 => "hasInstance",
  38 => "species",
  39 => "unscopables",
  40 => "iterator",
  41 => "asyncIterator",
  42 => "match",
  43 => "matchAll",
  44 => "replace",
  45 => "replaceAll",
  46 => "search",
  47 => "split",
  48 => "source",
  49 => "flags",
  50 => "global",
  51 => "ignoreCase",
  52 => "multiline",
  53 => "dotAll",
  54 => "sticky",
  55 => "unicode",
  56 => "unicodeSets",
  57 => "hasIndices",
  58 => "indices",
  59 => "groups",
  60 => "lastIndex",
  61 => "input",
  62 => "index",
  63 => "raw",
  64 => "rawJSON",
  65 => "isRawJSON",
  66 => "globalThis",
  67 => "undefined",
  68 => "Infinity",
  69 => "NaN",
  70 => "-0",
  71 => "-Infinity",
  72 => "__proto__",
  73 => "default",
  74 => "of",
  75 => "as",
  76 => "from",
  77 => "meta",
  78 => "brand",
  79 => "size",
  80 => "keys",
  81 => "values",
  82 => "entries",
  83 => "forEach",
  84 => "has",
  85 => "add",
  86 => "delete",
  87 => "clear",
  88 => "deref",
  89 => "register",
  90 => "unregister",
  91 => "adopt",
  92 => "defer",
  93 => "dispose",
  94 => "disposeAsync",
  95 => "disposed",
  96 => "use",
  97 => "asyncDispose",
  98 => "exec",
  99 => "test",
  100 => "compile",
  101 => "buffer",
  102 => "byteLength",
  103 => "byteOffset",
  104 => "detached",
  105 => "resizable",
  106 => "maxByteLength",
  107 => "resize",
  108 => "transfer",
  109 => "transferToFixedLength",
  110 => "BYTES_PER_ELEMENT",
  111 => "subarray",
  112 => "slice",
  113 => "fill",
  114 => "copyWithin",
  115 => "at",
  116 => "with",
  117 => "toReversed",
  118 => "toSorted",
  119 => "toSpliced",
  120 => "toWellFormed",
  121 => "isWellFormed",
  122 => "findLast",
  123 => "findLastIndex",
  124 => "find",
  125 => "findIndex",
  126 => "filter",
  127 => "map",
  128 => "reduce",
  129 => "reduceRight",
  130 => "some",
  131 => "every",
  132 => "includes",
  133 => "indexOf",
  134 => "lastIndexOf",
  135 => "join",
  136 => "push",
  137 => "pop",
  138 => "shift",
  139 => "unshift",
  140 => "splice",
  141 => "sort",
  142 => "reverse",
  143 => "concat",
  144 => "flat",
  145 => "flatMap",
  146 => "fromAsync",
  147 => "isArray",
  148 => "isError",
  149 => "groupBy",
  150 => "padStart",
  151 => "padEnd",
  152 => "repeat",
  153 => "trim",
  154 => "trimStart",
  155 => "trimEnd",
  156 => "charAt",
  157 => "charCodeAt",
  158 => "codePointAt",
  159 => "startsWith",
  160 => "endsWith",
  161 => "normalize",
  162 => "localeCompare",
  163 => "toLowerCase",
  164 => "toUpperCase",
  165 => "toLocaleLowerCase",
  166 => "toLocaleUpperCase",
  167 => "substring",
  168 => "encodeURI",
  169 => "decodeURI",
  170 => "encodeURIComponent",
  171 => "decodeURIComponent",
  172 => "parse",
  173 => "parseFloat",
  174 => "parseInt",
  175 => "stringify",
  176 => "isFinite",
  177 => "isInteger",
  178 => "isNaN",
  179 => "isSafeInteger",
  180 => "EPSILON",
  181 => "MAX_SAFE_INTEGER",
  182 => "MAX_VALUE",
  183 => "MIN_SAFE_INTEGER",
  184 => "MIN_VALUE",
  185 => "NEGATIVE_INFINITY",
  186 => "POSITIVE_INFINITY",
  187 => "SQRT1_2",
  188 => "SQRT2",
  189 => "abs",
  190 => "acos",
  191 => "acosh",
  192 => "asin",
  193 => "asinh",
  194 => "atan",
  195 => "atanh",
  196 => "atan2",
  197 => "cbrt",
  198 => "ceil",
  199 => "clz32",
  200 => "cos",
  201 => "cosh",
  202 => "exp",
  203 => "expm1",
  204 => "f16round",
  205 => "floor",
  206 => "fround",
  207 => "hypot",
  208 => "imul",
  209 => "log",
  210 => "log1p",
  211 => "log10",
  212 => "log2",
  213 => "max",
  214 => "min",
  215 => "pow",
  216 => "random",
  217 => "round",
  218 => "sign",
  219 => "sin",
  220 => "sinh",
  221 => "sqrt",
  222 => "tan",
  223 => "tanh",
  224 => "trunc",
  225 => "sumPrecise",
  226 => "toFixed",
  227 => "toPrecision",
  228 => "toExponential",
  229 => "isView",
  230 => "fromCharCode",
  231 => "fromCodePoint",
  232 => "getPrototypeOf",
  233 => "setPrototypeOf",
  234 => "getOwnPropertyDescriptor",
  235 => "getOwnPropertyDescriptors",
  236 => "getOwnPropertyNames",
  237 => "getOwnPropertySymbols",
  238 => "defineProperty",
  239 => "defineProperties",
  240 => "create",
  241 => "assign",
  242 => "freeze",
  243 => "seal",
  244 => "isFrozen",
  245 => "isSealed",
  246 => "preventExtensions",
  247 => "isExtensible",
  248 => "hasOwn",
  249 => "hasOwnProperty",
  250 => "propertyIsEnumerable",
  251 => "isPrototypeOf",
  252 => "ownKeys",
  253 => "deleteProperty",
  254 => "construct",
  255 => "Object",
  256 => "Function",
  257 => "Array",
  258 => "Number",
  259 => "String",
  260 => "Boolean",
  261 => "Symbol",
  262 => "BigInt",
  263 => "Math",
  264 => "JSON",
  265 => "Date",
  266 => "RegExp",
  267 => "Error",
  268 => "EvalError",
  269 => "RangeError",
  270 => "ReferenceError",
  271 => "SyntaxError",
  272 => "TypeError",
  273 => "URIError",
  274 => "AggregateError",
  275 => "SuppressedError",
  276 => "Promise",
  277 => "Proxy",
  278 => "Reflect",
  279 => "Map",
  280 => "Set",
  281 => "WeakMap",
  282 => "WeakSet",
  283 => "WeakRef",
  284 => "FinalizationRegistry",
  285 => "ArrayBuffer",
  286 => "SharedArrayBuffer",
  287 => "DataView",
  288 => "Int8Array",
  289 => "Uint8Array",
  290 => "Uint8ClampedArray",
  291 => "Int16Array",
  292 => "Uint16Array",
  293 => "Int32Array",
  294 => "Uint32Array",
  295 => "BigInt64Array",
  296 => "BigUint64Array",
  297 => "Float16Array",
  298 => "Float32Array",
  299 => "Float64Array",
  300 => "Iterator",
  301 => "Generator",
  302 => "GeneratorFunction",
  303 => "AsyncFunction",
  304 => "AsyncGenerator",
  305 => "AsyncGeneratorFunction",
  306 => "DisposableStack",
  307 => "AsyncDisposableStack",
  308 => "Temporal",
  309 => "Intl",
  310 => "toDateString",
  311 => "toTimeString",
  312 => "toUTCString",
  313 => "toLocaleDateString",
  314 => "toLocaleTimeString",
  315 => "toTemporalInstant",
  316 => "getTime",
  317 => "setTime",
  318 => "getFullYear",
  319 => "getUTCFullYear",
  320 => "setFullYear",
  321 => "setUTCFullYear",
  322 => "getMonth",
  323 => "setMonth",
  324 => "getDate",
  325 => "setDate",
  326 => "getDay",
  327 => "getUTCDay",
  328 => "getHours",
  329 => "setHours",
  330 => "getMinutes",
  331 => "setMinutes",
  332 => "getSeconds",
  333 => "setSeconds",
  334 => "getMilliseconds",
  335 => "setMilliseconds",
  336 => "getTimezoneOffset",
  337 => "getUTCMonth",
  338 => "getUTCDate",
  339 => "getUTCHours",
  340 => "getUTCMinutes",
  341 => "getUTCSeconds",
  342 => "getUTCMilliseconds",
  343 => "now",
  344 => "UTC",
  345 => "catch",
  346 => "finally",
  347 => "description",
}

/// Declares the well-known symbol segment after the string segment.
macro_rules! well_known_symbol_segment {
  ($( $rank:literal => $name:literal, )*) => {
    /// Well-known symbol descriptions, indexed by rank in this segment.
    const WELL_KNOWN_SYMBOL_LI: &[&str] = &[$( $name, )*];

    /// Declared ranks, checked against the array position at compile time.
    const WELL_KNOWN_SYMBOL_RANK_LI: &[u32] = &[$( $rank, )*];
    const _: () = check_id_sequence(WELL_KNOWN_SYMBOL_RANK_LI, 0);

    /// Perfect hash from description to the fixed symbol id.
    static SYMBOL_MAP: Map<&'static str, u32> = phf_map! {
      $( $name => PREDEFINED_STRING_COUNT + $rank, )*
    };
  };
}

well_known_symbol_segment! {
  0 => "Symbol.asyncDispose",
  1 => "Symbol.asyncIterator",
  2 => "Symbol.dispose",
  3 => "Symbol.hasInstance",
  4 => "Symbol.isConcatSpreadable",
  5 => "Symbol.iterator",
  6 => "Symbol.match",
  7 => "Symbol.matchAll",
  8 => "Symbol.replace",
  9 => "Symbol.search",
  10 => "Symbol.species",
  11 => "Symbol.split",
  12 => "Symbol.toPrimitive",
  13 => "Symbol.toStringTag",
  14 => "Symbol.unscopables",
}

/// Number of fixed builtin string atoms.
pub const PREDEFINED_STRING_COUNT: u32 = PREDEFINED_STRING_LI.len() as u32;
/// Number of fixed well-known symbol atoms.
pub const WELL_KNOWN_SYMBOL_COUNT: u32 = WELL_KNOWN_SYMBOL_LI.len() as u32;
/// Exclusive end of the fixed id range.
pub const PREDEFINED_COUNT: u32 = PREDEFINED_STRING_COUNT + WELL_KNOWN_SYMBOL_COUNT;

/// Looks up a builtin string atom by its exact text.
#[inline]
pub fn string_atom(name: &str) -> Option<AtomId> {
  STRING_MAP.get(name).map(|&id| AtomId::from_predefined(id))
}

/// Looks up a well-known symbol by its description, such as `Symbol.iterator`.
#[inline]
pub fn well_known_symbol(name: &str) -> Option<AtomId> {
  SYMBOL_MAP.get(name).map(|&id| AtomId::from_predefined(id))
}

/// Returns the fixed text of `id`, if it is a predefined atom.
pub fn name_of(id: AtomId) -> Option<&'static str> {
  let raw = id.to_bits();
  if raw >= PREDEFINED_COUNT {
    return None;
  }
  if raw < PREDEFINED_STRING_COUNT {
    PREDEFINED_STRING_LI.get(raw as usize).copied()
  } else {
    WELL_KNOWN_SYMBOL_LI
      .get((raw - PREDEFINED_STRING_COUNT) as usize)
      .copied()
  }
}

/// Returns the namespace of a predefined `id`.
pub fn kind_of(id: AtomId) -> Option<AtomKind> {
  let raw = id.to_bits();
  if raw >= PREDEFINED_COUNT {
    None
  } else if raw < PREDEFINED_STRING_COUNT {
    Some(AtomKind::String)
  } else {
    Some(AtomKind::Symbol)
  }
}
