//! Two-level shared page tables compiled from the Unicode Character Database.
//!
//! Every table maps a code point to a small value through a shared page index:
//! `value = page[page_index[cp / block] * block + cp % block]`.  Pages are
//! deduplicated by the generator, so equal 256-code-point runs share storage.

pub const MAX_CODE_POINT: u32 = 0x0010_FFFF;

const BLOCK: usize = 256;
const BLOCK_MASK: u32 = 0xFF;
const BLOCK_SHIFT: u32 = 8;
const BLOCK_NUM: usize = (MAX_CODE_POINT as usize + 1) / BLOCK;

// The binary-property table is dense, so smaller shared pages reduce its
// total size even though the index grows.
const FLAG_BLOCK: usize = 32;
const FLAG_BLOCK_MASK: u32 = 0x1F;
const FLAG_BLOCK_SHIFT: u32 = 5;
const FLAG_BLOCK_NUM: usize = (MAX_CODE_POINT as usize + 1) / FLAG_BLOCK;

static GC_INDEX: &[u8] = include_bytes!("../ucd/gc_index.bin");
static GC_PAGE: &[u8] = include_bytes!("../ucd/gc_page.bin");
static CCC_INDEX: &[u8] = include_bytes!("../ucd/ccc_index.bin");
static CCC_PAGE: &[u8] = include_bytes!("../ucd/ccc_page.bin");
static FLAG_INDEX: &[u8] = include_bytes!("../ucd/flag_index.bin");
static FLAG_PAGE: &[u8] = include_bytes!("../ucd/flag_page.bin");
static SCRIPT_INDEX: &[u8] = include_bytes!("../ucd/script_index.bin");
static SCRIPT_PAGE: &[u8] = include_bytes!("../ucd/script_page.bin");
static SCX_INDEX: &[u8] = include_bytes!("../ucd/scx_index.bin");
static SCX_PAGE: &[u8] = include_bytes!("../ucd/scx_page.bin");
static CASE_INDEX: &[u8] = include_bytes!("../ucd/case_index.bin");
static CASE_PAGE: &[u8] = include_bytes!("../ucd/case_page.bin");
static FOLD_INDEX: &[u8] = include_bytes!("../ucd/fold_index.bin");
static FOLD_PAGE: &[u8] = include_bytes!("../ucd/fold_page.bin");
static UCANON_INDEX: &[u8] = include_bytes!("../ucd/ucanon_index.bin");
static UCANON_PAGE: &[u8] = include_bytes!("../ucd/ucanon_page.bin");
static NFD_INDEX: &[u8] = include_bytes!("../ucd/nfd_index.bin");
static NFD_PAGE: &[u8] = include_bytes!("../ucd/nfd_page.bin");
static NFKD_INDEX: &[u8] = include_bytes!("../ucd/nfkd_index.bin");
static NFKD_PAGE: &[u8] = include_bytes!("../ucd/nfkd_page.bin");
static COMPOSE_INDEX: &[u8] = include_bytes!("../ucd/compose_index.bin");
static COMPOSE_PAGE: &[u8] = include_bytes!("../ucd/compose_page.bin");

pub(crate) static CASE_DATA: &[u8] = include_bytes!("../ucd/case_data.bin");
pub(crate) static FOLD_OFF: &[u8] = include_bytes!("../ucd/fold_off.bin");
pub(crate) static FOLD_LEN: &[u8] = include_bytes!("../ucd/fold_len.bin");
pub(crate) static FOLD_DATA: &[u8] = include_bytes!("../ucd/fold_data.bin");
pub(crate) static UCANON_OFF: &[u8] = include_bytes!("../ucd/ucanon_off.bin");
pub(crate) static UCANON_LEN: &[u8] = include_bytes!("../ucd/ucanon_len.bin");
pub(crate) static UCANON_DATA: &[u8] = include_bytes!("../ucd/ucanon_data.bin");
pub(crate) static NFD_DATA: &[u8] = include_bytes!("../ucd/nfd_data.bin");
pub(crate) static NFKD_DATA: &[u8] = include_bytes!("../ucd/nfkd_data.bin");
pub(crate) static COMPOSE_DATA: &[u8] = include_bytes!("../ucd/compose_data.bin");
pub(crate) static SCX_OFF: &[u8] = include_bytes!("../ucd/scx_off.bin");
pub(crate) static SCX_LEN: &[u8] = include_bytes!("../ucd/scx_len.bin");
pub(crate) static SCX_DATA: &[u8] = include_bytes!("../ucd/scx_data.bin");
pub(crate) static STRING_PROP_META: &[u8] = include_bytes!("../ucd/string_prop_meta.bin");
pub(crate) static STRING_PROP_RANGE: &[u8] = include_bytes!("../ucd/string_prop_range.bin");
pub(crate) static STRING_PROP_SEQ: &[u8] = include_bytes!("../ucd/string_prop_seq.bin");

const _: () = assert!(GC_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(GC_PAGE.len().is_multiple_of(BLOCK));
const _: () = assert!(CCC_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(CCC_PAGE.len().is_multiple_of(BLOCK));
const _: () = assert!(FLAG_INDEX.len() == FLAG_BLOCK_NUM * 2);
const _: () = assert!(FLAG_PAGE.len().is_multiple_of(FLAG_BLOCK * 8));
const _: () = assert!(SCRIPT_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(SCRIPT_PAGE.len().is_multiple_of(BLOCK));
const _: () = assert!(SCX_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(SCX_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(CASE_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(CASE_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(FOLD_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(FOLD_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(UCANON_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(UCANON_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(NFD_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(NFD_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(NFKD_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(NFKD_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(COMPOSE_INDEX.len() == BLOCK_NUM * 2);
const _: () = assert!(COMPOSE_PAGE.len().is_multiple_of(BLOCK * 2));
const _: () = assert!(STRING_PROP_META.len() == 7 * 4 * 4);

#[inline(always)]
fn shared_page(index: &[u8], block: usize) -> usize {
  u16::from_le_bytes([index[block * 2], index[block * 2 + 1]]) as usize
}

#[inline(always)]
fn page_u8(index: &[u8], page: &[u8], cp: u32) -> u8 {
  let block = (cp >> BLOCK_SHIFT) as usize;
  let offset = (cp & BLOCK_MASK) as usize;
  page[shared_page(index, block) * BLOCK + offset]
}

#[inline(always)]
fn page_u16(index: &[u8], page: &[u8], cp: u32) -> u16 {
  let block = (cp >> BLOCK_SHIFT) as usize;
  let offset = (cp & BLOCK_MASK) as usize;
  let position = (shared_page(index, block) * BLOCK + offset) * 2;
  u16::from_le_bytes([page[position], page[position + 1]])
}

#[inline(always)]
fn page_u64(index: &[u8], page: &[u8], cp: u32) -> u64 {
  let block = (cp >> FLAG_BLOCK_SHIFT) as usize;
  let offset = (cp & FLAG_BLOCK_MASK) as usize;
  let position = (shared_page(index, block) * FLAG_BLOCK + offset) * 8;
  u64::from_le_bytes([
    page[position],
    page[position + 1],
    page[position + 2],
    page[position + 3],
    page[position + 4],
    page[position + 5],
    page[position + 6],
    page[position + 7],
  ])
}

#[inline(always)]
pub(crate) fn gc_index(cp: u32) -> u8 {
  page_u8(GC_INDEX, GC_PAGE, cp)
}

#[inline(always)]
pub(crate) fn ccc(cp: u32) -> u8 {
  page_u8(CCC_INDEX, CCC_PAGE, cp)
}

#[inline(always)]
pub(crate) fn flag(cp: u32) -> u64 {
  page_u64(FLAG_INDEX, FLAG_PAGE, cp)
}

#[inline(always)]
pub(crate) fn script_id(cp: u32) -> u8 {
  page_u8(SCRIPT_INDEX, SCRIPT_PAGE, cp)
}

#[inline(always)]
pub(crate) fn scx_set(cp: u32) -> u16 {
  page_u16(SCX_INDEX, SCX_PAGE, cp)
}

#[inline(always)]
pub(crate) fn case_record(cp: u32) -> u16 {
  page_u16(CASE_INDEX, CASE_PAGE, cp)
}

#[inline(always)]
pub(crate) fn fold_class(cp: u32) -> u16 {
  page_u16(FOLD_INDEX, FOLD_PAGE, cp)
}

#[inline(always)]
pub(crate) fn ucanon_class(cp: u32) -> u16 {
  page_u16(UCANON_INDEX, UCANON_PAGE, cp)
}

#[inline(always)]
pub(crate) fn nfd_record(cp: u32) -> u16 {
  page_u16(NFD_INDEX, NFD_PAGE, cp)
}

#[inline(always)]
pub(crate) fn nfkd_record(cp: u32) -> u16 {
  page_u16(NFKD_INDEX, NFKD_PAGE, cp)
}

#[inline(always)]
pub(crate) fn compose_record(cp: u32) -> u16 {
  page_u16(COMPOSE_INDEX, COMPOSE_PAGE, cp)
}

#[inline(always)]
pub(crate) fn read_u8(data: &[u8], index: usize) -> u8 {
  data[index]
}

#[inline(always)]
pub(crate) fn read_u32(data: &[u8], index: usize) -> u32 {
  let position = index * 4;
  u32::from_le_bytes([
    data[position],
    data[position + 1],
    data[position + 2],
    data[position + 3],
  ])
}
