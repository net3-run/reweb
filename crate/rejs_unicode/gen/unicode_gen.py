#!/usr/bin/env python3
"""Compile UCD text files into the compact tables used by rejs_unicode.

The generated files are committed to the repository so the crate has no
runtime or build-time dependency on Unicode data.  Run this script only when
upgrading the Unicode version.

Usage:
  python3 gen/unicode_gen.py --ucd /path/to/ucd-17.0.0

Input file list (UCD 17.0.0):
  https://www.unicode.org/Public/17.0.0/ucd/UnicodeData.txt
  https://www.unicode.org/Public/17.0.0/ucd/DerivedCoreProperties.txt
  https://www.unicode.org/Public/17.0.0/ucd/PropList.txt
  https://www.unicode.org/Public/17.0.0/ucd/Scripts.txt
  https://www.unicode.org/Public/17.0.0/ucd/ScriptExtensions.txt
  https://www.unicode.org/Public/17.0.0/ucd/PropertyValueAliases.txt
  https://www.unicode.org/Public/17.0.0/ucd/CaseFolding.txt
  https://www.unicode.org/Public/17.0.0/ucd/SpecialCasing.txt
  https://www.unicode.org/Public/17.0.0/ucd/DerivedNormalizationProps.txt
  (CompositionExclusions.txt is subsumed by the derived property
   Full_Composition_Exclusion in DerivedNormalizationProps.txt.)
  https://www.unicode.org/Public/17.0.0/ucd/emoji/emoji-data.txt
  https://www.unicode.org/Public/17.0.0/emoji/emoji-sequences.txt
  https://www.unicode.org/Public/17.0.0/emoji/emoji-zwj-sequences.txt

The script only uses the Python standard library.  All output integers are
little-endian, independent of the host byte order.
"""

import argparse
import array
import os
import sys
from collections import defaultdict

MAX_CP = 0x10FFFF
BLOCK = 256
BLOCK_NUM = (MAX_CP + 1) // BLOCK
UCD_VERSION = "17.0.0"

# ---------------------------------------------------------------------------
# Fixed ordering shared with the Rust enums.  The index in this list is the
# value stored in the general-category page.
# ---------------------------------------------------------------------------

GC_LI = [
    ("Other", ["C", "Other"]),
    ("Control", ["Cc", "Control", "cntrl"]),
    ("Format", ["Cf", "Format"]),
    ("Unassigned", ["Cn", "Unassigned"]),
    ("PrivateUse", ["Co", "Private_Use"]),
    ("Surrogate", ["Cs", "Surrogate"]),
    ("Letter", ["L", "Letter"]),
    ("CasedLetter", ["LC", "Cased_Letter"]),
    ("LowercaseLetter", ["Ll", "Lowercase_Letter"]),
    ("ModifierLetter", ["Lm", "Modifier_Letter"]),
    ("OtherLetter", ["Lo", "Other_Letter"]),
    ("TitlecaseLetter", ["Lt", "Titlecase_Letter"]),
    ("UppercaseLetter", ["Lu", "Uppercase_Letter"]),
    ("Mark", ["M", "Mark", "Combining_Mark"]),
    ("SpacingMark", ["Mc", "Spacing_Mark"]),
    ("EnclosingMark", ["Me", "Enclosing_Mark"]),
    ("NonspacingMark", ["Mn", "Nonspacing_Mark"]),
    ("Number", ["N", "Number"]),
    ("DecimalNumber", ["Nd", "Decimal_Number", "digit"]),
    ("LetterNumber", ["Nl", "Letter_Number"]),
    ("OtherNumber", ["No", "Other_Number"]),
    ("Punctuation", ["P", "Punctuation", "punct"]),
    ("ConnectorPunctuation", ["Pc", "Connector_Punctuation"]),
    ("DashPunctuation", ["Pd", "Dash_Punctuation"]),
    ("ClosePunctuation", ["Pe", "Close_Punctuation"]),
    ("FinalPunctuation", ["Pf", "Final_Punctuation"]),
    ("InitialPunctuation", ["Pi", "Initial_Punctuation"]),
    ("OtherPunctuation", ["Po", "Other_Punctuation"]),
    ("OpenPunctuation", ["Ps", "Open_Punctuation"]),
    ("Symbol", ["S", "Symbol"]),
    ("CurrencySymbol", ["Sc", "Currency_Symbol"]),
    ("ModifierSymbol", ["Sk", "Modifier_Symbol"]),
    ("MathSymbol", ["Sm", "Math_Symbol"]),
    ("OtherSymbol", ["So", "Other_Symbol"]),
    ("Separator", ["Z", "Separator"]),
    ("LineSeparator", ["Zl", "Line_Separator"]),
    ("ParagraphSeparator", ["Zp", "Paragraph_Separator"]),
    ("SpaceSeparator", ["Zs", "Space_Separator"]),
]

GC_INDEX = {}
for _idx, (_variant, _aliases) in enumerate(GC_LI):
    for _alias in _aliases:
        GC_INDEX[_alias] = _idx

# Binary property order is also the bit position in the flag table.
BINARY_PROPERTY_LI = [
    ("Ascii", ["ASCII"]),
    ("AsciiHexDigit", ["ASCII_Hex_Digit", "AHex"]),
    ("Alphabetic", ["Alphabetic", "Alpha"]),
    ("Any", ["Any"]),
    ("Assigned", ["Assigned"]),
    ("BidiControl", ["Bidi_Control", "Bidi_C"]),
    ("BidiMirrored", ["Bidi_Mirrored", "Bidi_M"]),
    ("CaseIgnorable", ["Case_Ignorable", "CI"]),
    ("Cased", ["Cased"]),
    ("ChangesWhenCasefolded", ["Changes_When_Casefolded", "CWCF"]),
    ("ChangesWhenCasemapped", ["Changes_When_Casemapped", "CWCM"]),
    ("ChangesWhenLowercased", ["Changes_When_Lowercased", "CWL"]),
    ("ChangesWhenNfkcCasefolded", ["Changes_When_NFKC_Casefolded", "CWKCF"]),
    ("ChangesWhenTitlecased", ["Changes_When_Titlecased", "CWT"]),
    ("ChangesWhenUppercased", ["Changes_When_Uppercased", "CWU"]),
    ("Dash", ["Dash"]),
    ("DefaultIgnorableCodePoint", ["Default_Ignorable_Code_Point", "DI"]),
    ("Deprecated", ["Deprecated", "Dep"]),
    ("Diacritic", ["Diacritic", "Dia"]),
    ("Emoji", ["Emoji"]),
    ("EmojiComponent", ["Emoji_Component", "EComp"]),
    ("EmojiModifier", ["Emoji_Modifier", "EMod"]),
    ("EmojiModifierBase", ["Emoji_Modifier_Base", "EBase"]),
    ("EmojiPresentation", ["Emoji_Presentation", "EPres"]),
    ("ExtendedPictographic", ["Extended_Pictographic", "ExtPict"]),
    ("Extender", ["Extender", "Ext"]),
    ("GraphemeBase", ["Grapheme_Base", "Gr_Base"]),
    ("GraphemeExtend", ["Grapheme_Extend", "Gr_Ext"]),
    ("HexDigit", ["Hex_Digit", "Hex"]),
    ("IdsBinaryOperator", ["IDS_Binary_Operator", "IDSB"]),
    ("IdsTrinaryOperator", ["IDS_Trinary_Operator", "IDST"]),
    ("IdContinue", ["ID_Continue", "IDC"]),
    ("IdStart", ["ID_Start", "IDS"]),
    ("Ideographic", ["Ideographic", "Ideo"]),
    ("JoinControl", ["Join_Control", "Join_C"]),
    ("LogicalOrderException", ["Logical_Order_Exception", "LOE"]),
    ("Lowercase", ["Lowercase", "Lower"]),
    ("Math", ["Math"]),
    ("NoncharacterCodePoint", ["Noncharacter_Code_Point", "NChar"]),
    ("PatternSyntax", ["Pattern_Syntax", "Pat_Syn"]),
    ("PatternWhiteSpace", ["Pattern_White_Space", "Pat_WS"]),
    ("QuotationMark", ["Quotation_Mark", "QMark"]),
    ("Radical", ["Radical"]),
    ("RegionalIndicator", ["Regional_Indicator", "RI"]),
    ("SentenceTerminal", ["Sentence_Terminal", "STerm"]),
    ("SoftDotted", ["Soft_Dotted", "SD"]),
    ("TerminalPunctuation", ["Terminal_Punctuation", "Term"]),
    ("UnifiedIdeograph", ["Unified_Ideograph", "UIdeo"]),
    ("Uppercase", ["Uppercase", "Upper"]),
    ("VariationSelector", ["Variation_Selector", "VS"]),
    ("WhiteSpace", ["White_Space", "WSpace", "space"]),
    ("XidContinue", ["XID_Continue", "XIDC"]),
    ("XidStart", ["XID_Start", "XIDS"]),
]

PROP_BIT = {}
for _idx, (_variant, _aliases) in enumerate(BINARY_PROPERTY_LI):
    for _alias in _aliases:
        PROP_BIT[_alias] = _idx

# Derived bit used only by the ECMAScript whitespace predicate.  It is not a
# Unicode binary property and is therefore not part of the public enum.
JS_WHITESPACE_BIT = len(BINARY_PROPERTY_LI)

STRING_PROPERTY_LI = [
    ("BasicEmoji", "Basic_Emoji"),
    ("EmojiKeycapSequence", "Emoji_Keycap_Sequence"),
    ("RgiEmojiModifierSequence", "RGI_Emoji_Modifier_Sequence"),
    ("RgiEmojiFlagSequence", "RGI_Emoji_Flag_Sequence"),
    ("RgiEmojiTagSequence", "RGI_Emoji_Tag_Sequence"),
    ("RgiEmojiZwjSequence", "RGI_Emoji_ZWJ_Sequence"),
    ("RgiEmoji", "RGI_Emoji"),
]

STRING_PROPERTY_NAME = [name for _variant, name in STRING_PROPERTY_LI]
STRING_PROPERTY_INDEX = {
    name: idx for idx, (_variant, name) in enumerate(STRING_PROPERTY_LI)
}

ASCII_WHITESPACE = {0x09, 0x0B, 0x0C, 0x20}


def read_lines(path):
    with open(path, "r", encoding="utf-8") as handle:
        for line in handle:
            line = line.split("#", 1)[0].strip()
            if line:
                yield line


def parse_range(field):
    field = field.strip()
    if ".." in field:
        start, end = field.split("..")
        return int(start, 16), int(end, 16)
    value = int(field, 16)
    return value, value


def parse_cp_list(field):
    return tuple(int(item, 16) for item in field.split())


def fill_byte(arr, start, end, value):
    arr[start : end + 1] = bytes([value]) * (end - start + 1)


def fill_array(arr, start, end, value):
    arr[start : end + 1] = array.array(arr.typecode, [value]) * (end - start + 1)


def le_bytes(arr):
    if sys.byteorder == "little":
        return arr.tobytes()
    copy = array.array(arr.typecode, arr)
    copy.byteswap()
    return copy.tobytes()


def u32_bytes(values):
    return le_bytes(array.array("I", values))


class DisjointSet:
    def __init__(self):
        self.parent = {}

    def find(self, item):
        parent = self.parent
        parent.setdefault(item, item)
        root = item
        while parent[root] != root:
            root = parent[root]
        while parent[item] != root:
            parent[item], item = root, parent[item]
        return root

    def union(self, left, right):
        left_root = self.find(left)
        right_root = self.find(right)
        if left_root != right_root:
            self.parent[right_root] = left_root


def build_trie(values, item_bytes, block_size=BLOCK):
    """Return (index_bytes, page_bytes) for a two-level page table."""
    if len(values) != MAX_CP + 1:
        raise ValueError("value table has the wrong size")
    cache = {}
    index = array.array("H")
    page_li = []
    for start in range(0, len(values), block_size):
        block = values[start : start + block_size]
        if item_bytes == 1:
            key = bytes(block)
        elif item_bytes == 2:
            key = le_bytes(array.array("H", block))
        elif item_bytes == 4:
            key = le_bytes(array.array("I", block))
        elif item_bytes == 8:
            key = le_bytes(array.array("Q", block))
        else:
            raise ValueError("unsupported item size")
        page = cache.get(key)
        if page is None:
            page = len(page_li)
            if page > 0xFFFF:
                raise ValueError("too many shared pages")
            cache[key] = page
            page_li.append(key)
        index.append(page)
    return le_bytes(index), b"".join(page_li)


def add_record(data, offsets, record):
    key = tuple(record)
    offset = offsets.get(key)
    if offset is None:
        offset = len(data)
        if offset > 0xFFFF:
            raise ValueError("record offset does not fit in u16")
        data.extend(key)
        offsets[key] = offset
    return offset


def intern_set(set_map, set_li, item):
    key = frozenset(item)
    index = set_map.get(key)
    if index is None:
        index = len(set_li)
        if index > 0xFFFF:
            raise ValueError("too many script extension sets")
        set_map[key] = index
        set_li.append(tuple(sorted(key)))
    return index


def hangul_decompose(cp):
    s_base = 0xAC00
    l_base = 0x1100
    v_base = 0x1161
    t_base = 0x11A7
    l_count = 19
    v_count = 21
    t_count = 28
    n_count = v_count * t_count
    s_count = l_count * n_count
    index = cp - s_base
    if not (0 <= index < s_count):
        return (cp,)
    lead = l_base + index // n_count
    vowel = v_base + (index % n_count) // t_count
    tail_index = index % t_count
    if tail_index == 0:
        return (lead, vowel)
    return (lead, vowel, t_base + tail_index)


def is_hangul_syllable(cp):
    return 0xAC00 <= cp <= 0xD7A3


def merge_range(range_li):
    if not range_li:
        return []
    ordered = sorted(range_li)
    merged = [list(ordered[0])]
    for start, end in ordered[1:]:
        last = merged[-1]
        if start <= last[1] + 1:
            if end > last[1]:
                last[1] = end
        else:
            merged.append([start, end])
    return [(start, end) for start, end in merged]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--ucd", required=True, help="directory with UCD text files")
    parser.add_argument(
        "--out",
        default=os.path.join(os.path.dirname(__file__), "..", "ucd"),
        help="output directory for binary tables",
    )
    parser.add_argument(
        "--src",
        default=os.path.join(os.path.dirname(__file__), "..", "src"),
        help="output directory for generated Rust name tables",
    )
    args = parser.parse_args()

    ucd = args.ucd
    out_dir = os.path.abspath(args.out)
    src_dir = os.path.abspath(args.src)
    os.makedirs(out_dir, exist_ok=True)

    total = MAX_CP + 1
    gc = bytearray([GC_INDEX["Cn"]]) * total
    ccc = bytearray(total)
    flags = array.array("Q", [0]) * total
    script = bytearray(total)
    scx_set = array.array("H", [0]) * total

    lower = {}
    upper = {}
    decomp = {}
    simple_fold = {}

    # ---- UnicodeData.txt -------------------------------------------------
    bidi_mirrored_bit = 1 << PROP_BIT["Bidi_Mirrored"]
    data_lines = list(read_lines(os.path.join(ucd, "UnicodeData.txt")))
    index = 0
    while index < len(data_lines):
        fields = data_lines[index].split(";")
        cp = int(fields[0], 16)
        name = fields[1]
        if name.endswith(", First>"):
            last_fields = data_lines[index + 1].split(";")
            end = int(last_fields[0], 16)
            fill_byte(gc, cp, end, GC_INDEX[fields[2]])
            fill_byte(ccc, cp, end, int(fields[3]) if fields[3] else 0)
            if len(fields) > 9 and fields[9] == "Y":
                for item in range(cp, end + 1):
                    flags[item] |= bidi_mirrored_bit
            index += 2
            continue
        gc[cp] = GC_INDEX[fields[2]]
        ccc[cp] = int(fields[3]) if fields[3] else 0
        if len(fields) > 9 and fields[9] == "Y":
            flags[cp] |= bidi_mirrored_bit
        if fields[5]:
            if fields[5].startswith("<"):
                mapping = fields[5].split(">", 1)[1].strip()
                decomp[cp] = (parse_cp_list(mapping), True)
            else:
                decomp[cp] = (parse_cp_list(fields[5]), False)
        if fields[12]:
            upper[cp] = (int(fields[12], 16),)
        if fields[13]:
            lower[cp] = (int(fields[13], 16),)
        index += 1

    # ---- SpecialCasing.txt (language-independent entries only) -----------
    for line in read_lines(os.path.join(ucd, "SpecialCasing.txt")):
        fields = [item.strip() for item in line.split(";")]
        cp = int(fields[0], 16)
        condition = fields[4] if len(fields) > 4 else ""
        if condition:
            continue
        low = parse_cp_list(fields[1]) if fields[1] else ()
        up = parse_cp_list(fields[3]) if fields[3] else ()
        if low:
            lower[cp] = low
        if up:
            upper[cp] = up

    # ---- CaseFolding.txt -------------------------------------------------
    for line in read_lines(os.path.join(ucd, "CaseFolding.txt")):
        fields = [item.strip() for item in line.split(";")]
        status = fields[1]
        if status in ("C", "S"):
            mapping = parse_cp_list(fields[2])
            if len(mapping) != 1:
                raise ValueError("simple case folding must be one code point")
            simple_fold[int(fields[0], 16)] = mapping[0]

    # ---- Script aliases --------------------------------------------------
    script_alias = {}
    script_long_li = set()
    for line in read_lines(os.path.join(ucd, "PropertyValueAliases.txt")):
        fields = [item.strip() for item in line.split(";")]
        if fields[0] != "sc":
            continue
        aliases = [item for item in fields[1:] if item]
        if len(aliases) < 2:
            continue
        long_name = aliases[1]
        script_long_li.add(long_name)
        for alias in aliases:
            previous = script_alias.get(alias)
            if previous is not None and previous != long_name:
                raise ValueError("ambiguous script alias: " + alias)
            script_alias[alias] = long_name

    script_long_li.discard("Unknown")
    script_order = ["Unknown"] + sorted(script_long_li)
    script_id = {name: idx for idx, name in enumerate(script_order)}
    if len(script_order) > 255:
        raise ValueError("script id does not fit in u8")

    # ---- Scripts.txt -----------------------------------------------------
    for line in read_lines(os.path.join(ucd, "Scripts.txt")):
        fields = [item.strip() for item in line.split(";")]
        start, end = parse_range(fields[0])
        name = fields[1]
        if name not in script_id:
            raise ValueError("unknown script: " + name)
        fill_byte(script, start, end, script_id[name])

    # ---- ScriptExtensions.txt -------------------------------------------
    set_map = {}
    set_li = [()]
    for line in read_lines(os.path.join(ucd, "ScriptExtensions.txt")):
        fields = [item.strip() for item in line.split(";")]
        start, end = parse_range(fields[0])
        ids = []
        for alias in fields[1].split():
            long_name = script_alias.get(alias)
            if long_name is None:
                raise ValueError("unknown script alias: " + alias)
            ids.append(script_id[long_name])
        set_id = intern_set(set_map, set_li, ids)
        fill_array(scx_set, start, end, set_id)

    # ---- Binary properties ----------------------------------------------
    for file_name in (
        "DerivedCoreProperties.txt",
        "PropList.txt",
        "emoji-data.txt",
    ):
        path = os.path.join(ucd, file_name)
        if not os.path.exists(path):
            path = os.path.join(ucd, "emoji", file_name)
        for line in read_lines(path):
            fields = [item.strip() for item in line.split(";")]
            prop = fields[1]
            bit_index = PROP_BIT.get(prop)
            if bit_index is None:
                continue
            bit = 1 << bit_index
            start, end = parse_range(fields[0])
            for cp in range(start, end + 1):
                flags[cp] |= bit

    ascii_bit = 1 << PROP_BIT["ASCII"]
    any_bit = 1 << PROP_BIT["Any"]
    assigned_bit = 1 << PROP_BIT["Assigned"]
    js_space_bit = 1 << JS_WHITESPACE_BIT
    unassigned_index = GC_INDEX["Cn"]
    space_separator_index = GC_INDEX["Zs"]
    for cp in range(total):
        value = flags[cp]
        if cp < 0x80:
            value |= ascii_bit
        value |= any_bit
        if gc[cp] != unassigned_index:
            value |= assigned_bit
        if (
            gc[cp] == space_separator_index
            or cp in ASCII_WHITESPACE
            or cp == 0xFEFF
        ):
            value |= js_space_bit
        flags[cp] = value

    # ---- Full case mapping records --------------------------------------
    case_rec = array.array("H", [0]) * total
    case_data = [0]
    case_offsets = {}
    for cp in range(total):
        low = lower.get(cp, ())
        up = upper.get(cp, ())
        if low == (cp,):
            low = ()
        if up == (cp,):
            up = ()
        if not low and not up:
            continue
        if len(low) > 3 or len(up) > 3:
            raise ValueError("case mapping is longer than three code points")
        record = (len(low), len(up)) + low + up
        offset = add_record(case_data, case_offsets, record)
        if offset == 0:
            raise ValueError("case record offset must be non-zero")
        case_rec[cp] = offset

    # ---- Simple case folding equivalence classes -------------------------
    dsu = DisjointSet()
    for source, target in simple_fold.items():
        dsu.union(source, target)
    fold_group = defaultdict(list)
    for cp in dsu.parent:
        fold_group[dsu.find(cp)].append(cp)
    fold_cls = array.array("H", [0]) * total
    fold_off = []
    fold_len = []
    fold_data = []
    fold_offsets = {}
    fold_class_id = 0
    for member_li in fold_group.values():
        if len(member_li) <= 1:
            continue
        member_li.sort()
        key = simple_fold.get(member_li[0], member_li[0])
        for member in member_li:
            if simple_fold.get(member, member) != key:
                raise ValueError("case folding class is not idempotent")
        if len(member_li) > 4:
            raise ValueError("case folding class has more than four members")
        record = (key,) + tuple(member_li)
        offset = add_record(fold_data, fold_offsets, record)
        fold_class_id += 1
        if fold_class_id > 0xFFFF:
            raise ValueError("too many case folding classes")
        fold_off.append(offset)
        fold_len.append(len(member_li))
        for member in member_li:
            fold_cls[member] = fold_class_id

    # ---- Non-unicode canonical equivalence classes -----------------------
    def canonical_key(cp):
        if cp > 0xFFFF:
            return cp
        mapped = upper.get(cp, (cp,))
        if len(mapped) != 1:
            return cp
        value = mapped[0]
        if value > 0xFFFF:
            return cp
        if cp >= 128 and value < 128:
            return cp
        return value

    ucanon_cls = array.array("H", [0]) * total
    ucanon_off = []
    ucanon_len = []
    ucanon_data = []
    ucanon_offsets = {}
    ucanon_class_id = 0

    def add_ucanon(key, member_li):
        nonlocal ucanon_class_id
        if len(member_li) > 4:
            raise ValueError("canonical class has more than four members")
        record = (key,) + tuple(member_li)
        offset = add_record(ucanon_data, ucanon_offsets, record)
        ucanon_class_id += 1
        if ucanon_class_id > 0xFFFF:
            raise ValueError("too many canonical classes")
        ucanon_off.append(offset)
        ucanon_len.append(len(member_li))
        for member in member_li:
            ucanon_cls[member] = ucanon_class_id

    for member_li in fold_group.values():
        bmp_li = sorted(cp for cp in member_li if cp <= 0xFFFF)
        if len(bmp_li) <= 1:
            continue
        partition = defaultdict(list)
        for cp in bmp_li:
            partition[canonical_key(cp)].append(cp)
        multi = [items for items in partition.values() if len(items) > 1]
        if len(multi) > 1:
            raise ValueError("case folding class has two non-trivial canonical parts")
        if multi:
            member_li = multi[0]
            add_ucanon(canonical_key(member_li[0]), member_li)
    for cp in range(0x10000):
        key = canonical_key(cp)
        if ucanon_cls[cp] == 0 and key != cp:
            add_ucanon(key, [cp])

    # ---- Normalization tables -------------------------------------------
    canon_memo = {}
    compat_memo = {}

    def canon_decompose(cp):
        cached = canon_memo.get(cp)
        if cached is not None:
            return cached
        if is_hangul_syllable(cp):
            result = hangul_decompose(cp)
        else:
            entry = decomp.get(cp)
            if entry is None or entry[1]:
                result = (cp,)
            else:
                result_li = []
                for item in entry[0]:
                    result_li.extend(canon_decompose(item))
                result = tuple(result_li)
        canon_memo[cp] = result
        return result

    def compat_decompose(cp):
        cached = compat_memo.get(cp)
        if cached is not None:
            return cached
        if is_hangul_syllable(cp):
            result = hangul_decompose(cp)
        else:
            entry = decomp.get(cp)
            if entry is None:
                result = (cp,)
            else:
                result_li = []
                for item in entry[0]:
                    result_li.extend(compat_decompose(item))
                result = tuple(result_li)
        compat_memo[cp] = result
        return result

    nfd_rec = array.array("H", [0]) * total
    nfkd_rec = array.array("H", [0]) * total
    nfd_data = [0]
    nfkd_data = [0]
    nfd_offsets = {}
    nfkd_offsets = {}
    for cp in sorted(decomp):
        canonical = canon_decompose(cp)
        if canonical != (cp,):
            offset = add_record(nfd_data, nfd_offsets, (len(canonical),) + canonical)
            nfd_rec[cp] = offset
        compatibility = compat_decompose(cp)
        if compatibility != (cp,):
            offset = add_record(
                nfkd_data, nfkd_offsets, (len(compatibility),) + compatibility
            )
            nfkd_rec[cp] = offset

    excluded = bytearray(total)
    nfkc_casefolded_bit = 1 << PROP_BIT["Changes_When_NFKC_Casefolded"]
    for line in read_lines(os.path.join(ucd, "DerivedNormalizationProps.txt")):
        fields = [item.strip() for item in line.split(";")]
        prop = fields[1]
        if prop == "Full_Composition_Exclusion":
            start, end = parse_range(fields[0])
            fill_byte(excluded, start, end, 1)
        elif prop == "NFKC_CF":
            start, end = parse_range(fields[0])
            mapping = parse_cp_list(fields[2]) if len(fields) > 2 and fields[2] else ()
            if start == end and mapping == (start,):
                continue
            for cp in range(start, end + 1):
                flags[cp] |= nfkc_casefolded_bit

    compose_first = defaultdict(list)
    for cp, (mapping, is_compat) in decomp.items():
        if is_compat or len(mapping) != 2 or excluded[cp]:
            continue
        compose_first[mapping[0]].append((mapping[1], cp))
    compose_rec = array.array("H", [0]) * total
    compose_data = [0]
    compose_offsets = {}
    for first in sorted(compose_first):
        pairs = sorted(compose_first[first])
        record = [len(pairs)]
        for second, result in pairs:
            record.extend((second, result))
        offset = add_record(compose_data, compose_offsets, record)
        if offset == 0:
            raise ValueError("composition record offset must be non-zero")
        compose_rec[first] = offset

    # ---- Properties of strings ------------------------------------------
    emoji_range = defaultdict(list)
    emoji_sequence = defaultdict(list)
    for file_name in ("emoji-sequences.txt", "emoji-zwj-sequences.txt"):
        path = os.path.join(ucd, file_name)
        if not os.path.exists(path):
            path = os.path.join(ucd, "emoji", file_name)
        for line in read_lines(path):
            fields = [item.strip() for item in line.split(";")]
            if len(fields) < 2:
                continue
            prop = fields[1]
            if prop not in STRING_PROPERTY_INDEX:
                continue
            if ".." in fields[0]:
                start, end = parse_range(fields[0])
                emoji_range[prop].append((start, end))
            else:
                sequence = parse_cp_list(fields[0])
                if len(sequence) == 1:
                    emoji_range[prop].append((sequence[0], sequence[0]))
                else:
                    emoji_sequence[prop].append(sequence)

    rgi_name = "RGI_Emoji"
    for prop in STRING_PROPERTY_NAME:
        if prop == rgi_name:
            continue
        emoji_range[rgi_name].extend(emoji_range[prop])
        emoji_sequence[rgi_name].extend(emoji_sequence[prop])
    for prop in STRING_PROPERTY_NAME:
        emoji_range[prop] = merge_range(emoji_range[prop])
        emoji_sequence[prop] = sorted(set(emoji_sequence[prop]))

    range_data = []
    sequence_data = []
    string_meta = []
    for prop in STRING_PROPERTY_NAME:
        range_start = len(range_data) // 2
        for start, end in emoji_range[prop]:
            range_data.extend((start, end))
        range_len = len(emoji_range[prop])
        sequence_start = len(sequence_data)
        for sequence in emoji_sequence[prop]:
            sequence_data.append(len(sequence))
            sequence_data.extend(sequence)
        sequence_len = len(emoji_sequence[prop])
        string_meta.extend((range_start, range_len, sequence_start, sequence_len))

    # ---- Build two-level page tables ------------------------------------
    tables = {}
    tables["gc"] = build_trie(gc, 1)
    tables["ccc"] = build_trie(ccc, 1)
    tables["flag"] = build_trie(flags, 8, 32)
    tables["script"] = build_trie(script, 1)
    tables["scx"] = build_trie(scx_set, 2)
    tables["case"] = build_trie(case_rec, 2)
    tables["fold"] = build_trie(fold_cls, 2)
    tables["ucanon"] = build_trie(ucanon_cls, 2)
    tables["nfd"] = build_trie(nfd_rec, 2)
    tables["nfkd"] = build_trie(nfkd_rec, 2)
    tables["compose"] = build_trie(compose_rec, 2)

    def write(name, payload):
        with open(os.path.join(out_dir, name), "wb") as handle:
            handle.write(payload)

    for name, (page_index, page_data) in tables.items():
        write(name + "_index.bin", page_index)
        write(name + "_page.bin", page_data)

    scx_off = []
    scx_len = []
    scx_data = []
    for item in set_li:
        scx_off.append(len(scx_data))
        scx_len.append(len(item))
        scx_data.extend(item)
    write("scx_off.bin", u32_bytes(scx_off))
    write("scx_len.bin", bytes(scx_len))
    write("scx_data.bin", bytes(scx_data))

    write("case_data.bin", u32_bytes(case_data))
    write("fold_off.bin", u32_bytes(fold_off))
    write("fold_len.bin", bytes(fold_len))
    write("fold_data.bin", u32_bytes(fold_data))
    write("ucanon_off.bin", u32_bytes(ucanon_off))
    write("ucanon_len.bin", bytes(ucanon_len))
    write("ucanon_data.bin", u32_bytes(ucanon_data))
    write("nfd_data.bin", u32_bytes(nfd_data))
    write("nfkd_data.bin", u32_bytes(nfkd_data))
    write("compose_data.bin", u32_bytes(compose_data))
    write("string_prop_meta.bin", u32_bytes(string_meta))
    write("string_prop_range.bin", u32_bytes(range_data))
    write("string_prop_seq.bin", u32_bytes(sequence_data))
    write("VERSION", ("Unicode " + UCD_VERSION + "\n").encode("ascii"))

    # ---- Generated Rust name tables -------------------------------------
    prop_lines = [
        "// Generated by gen/unicode_gen.py from UCD " + UCD_VERSION + ".",
        "// Do not edit by hand.",
        "",
        "use super::prop::{BinaryProperty, GeneralCategory, StringPropertyKind};",
        "",
        "pub fn binary_property_by_name(name: &str) -> Option<BinaryProperty> {",
        "  match name {",
    ]
    for variant, aliases in BINARY_PROPERTY_LI:
        pattern = " | ".join('"' + alias + '"' for alias in aliases)
        prop_lines.append("    " + pattern + " => Some(BinaryProperty::" + variant + "),")
    prop_lines.extend(["    _ => None,", "  }", "}", ""])
    prop_lines.extend(
        [
            "pub fn general_category_by_name(name: &str) -> Option<GeneralCategory> {",
            "  match name {",
        ]
    )
    for variant, aliases in GC_LI:
        pattern = " | ".join('"' + alias + '"' for alias in aliases)
        prop_lines.append("    " + pattern + " => Some(GeneralCategory::" + variant + "),")
    prop_lines.extend(["    _ => None,", "  }", "}", ""])
    prop_lines.extend(
        [
            "pub fn string_property_by_name(name: &str) -> Option<StringPropertyKind> {",
            "  match name {",
        ]
    )
    for variant, property_name in STRING_PROPERTY_LI:
        prop_lines.append(
            '    "' + property_name + '" => Some(StringPropertyKind::' + variant + "),"
        )
    prop_lines.extend(["    _ => None,", "  }", "}", ""])
    with open(os.path.join(src_dir, "prop_name.rs"), "w", encoding="utf-8") as handle:
        handle.write("\n".join(prop_lines))

    script_alias_id = {}
    for alias, long_name in script_alias.items():
        if long_name == "Katakana_Or_Hiragana":
            continue
        script_alias_id[alias] = script_id[long_name]
    script_alias_group = defaultdict(list)
    for alias, alias_id in script_alias_id.items():
        script_alias_group[alias_id].append(alias)
    script_lines = [
        "// Generated by gen/unicode_gen.py from UCD " + UCD_VERSION + ".",
        "// Do not edit by hand.",
        "",
        "use super::prop::Script;",
        "",
        "pub fn script_by_name(name: &str) -> Option<Script> {",
        "  match name {",
    ]
    for alias_id in sorted(script_alias_group):
        aliases = sorted(script_alias_group[alias_id])
        pattern = " | ".join('"' + alias + '"' for alias in aliases)
        script_lines.append(
            "    " + pattern + " => Some(Script::from_id(" + str(alias_id) + ")),"
        )
    script_lines.extend(["    _ => None,", "  }", "}", ""])
    with open(os.path.join(src_dir, "script_name.rs"), "w", encoding="utf-8") as handle:
        handle.write("\n".join(script_lines))

    print("Unicode " + UCD_VERSION)
    print("scripts:", len(script_order), "script extension sets:", len(set_li))
    print(
        "case records:",
        len(case_data),
        "words; fold classes:",
        fold_class_id,
        "canonical classes:",
        ucanon_class_id,
    )
    print(
        "nfd words:",
        len(nfd_data),
        "nfkd words:",
        len(nfkd_data),
        "compose words:",
        len(compose_data),
    )
    for prop in STRING_PROPERTY_NAME:
        print(
            "string property",
            prop,
            "ranges",
            len(emoji_range[prop]),
            "sequences",
            len(emoji_sequence[prop]),
        )
    total_bytes = sum(
        os.path.getsize(os.path.join(out_dir, name)) for name in os.listdir(out_dir)
    )
    print("table bytes:", total_bytes)


if __name__ == "__main__":
    main()
