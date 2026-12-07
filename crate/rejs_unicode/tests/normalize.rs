use rejs_unicode::{NormalForm, canonical_combining_class, normalize};

fn form(form: NormalForm, input: &[u32]) -> Vec<u32> {
  let mut output = Vec::new();
  normalize(form, input, &mut output);
  output
}

#[test]
fn canonical_decomposition_and_composition() {
  assert_eq!(form(NormalForm::Nfd, &[0x00E9]), [0x0065, 0x0301]);
  assert_eq!(form(NormalForm::Nfc, &[0x0065, 0x0301]), [0x00E9]);
  assert_eq!(form(NormalForm::Nfd, &[0x00C5]), [0x0041, 0x030A]);
  assert_eq!(form(NormalForm::Nfc, &[0x0041, 0x030A]), [0x00C5]);
  assert_eq!(form(NormalForm::Nfd, &[0x212B]), [0x0041, 0x030A]);
}

#[test]
fn hangul_is_algorithmic() {
  assert_eq!(form(NormalForm::Nfd, &[0xAC00]), [0x1100, 0x1161]);
  assert_eq!(form(NormalForm::Nfc, &[0x1100, 0x1161]), [0xAC00]);
  assert_eq!(form(NormalForm::Nfd, &[0xAC01]), [0x1100, 0x1161, 0x11A8]);
  assert_eq!(form(NormalForm::Nfc, &[0x1100, 0x1161, 0x11A8]), [0xAC01]);
}

#[test]
fn compatibility_decomposition() {
  assert_eq!(form(NormalForm::Nfkd, &[0xFB01]), [0x0066, 0x0069]);
  assert_eq!(form(NormalForm::Nfkc, &[0xFB01]), [0x0066, 0x0069]);
  assert_eq!(form(NormalForm::Nfkd, &[0x00A0]), [0x0020]);
  assert_eq!(form(NormalForm::Nfd, &[0x00A0]), [0x00A0]);
}

#[test]
fn canonical_ordering_is_stable() {
  assert_eq!(
    form(NormalForm::Nfd, &[0x0065, 0x0301, 0x0323]),
    [0x0065, 0x0323, 0x0301]
  );
  assert_eq!(canonical_combining_class(0x0301), 230);
  assert_eq!(canonical_combining_class(0x0323), 220);
  assert_eq!(canonical_combining_class(0x0065), 0);
}

#[test]
fn composition_exclusion_stays_decomposed() {
  assert_eq!(form(NormalForm::Nfd, &[0x0958]), [0x0915, 0x093C]);
  assert_eq!(form(NormalForm::Nfc, &[0x0915, 0x093C]), [0x0915, 0x093C]);
}

#[test]
fn leading_combining_marks_do_not_compose() {
  assert_eq!(form(NormalForm::Nfd, &[0x0301, 0x0323]), [0x0323, 0x0301]);
  assert_eq!(form(NormalForm::Nfc, &[0x0301, 0x0323]), [0x0323, 0x0301]);
}

#[test]
fn normalization_replaces_output() {
  let mut output = vec![0xFFFF];
  normalize(NormalForm::Nfc, &[0x0065, 0x0301], &mut output);
  assert_eq!(output, [0x00E9]);
}

#[test]
fn normalization_is_idempotent() {
  let composed = form(NormalForm::Nfc, &[0x0065, 0x0301, 0x0323]);
  assert_eq!(form(NormalForm::Nfc, &composed), composed);
}
