# 导出回归基准

- `export_golden_13_annotations_640x480.png` 由
  `crates/padada-core/tests/export_golden.rs` 生成并逐像素比对。
- 重新生成：`PADADA_UPDATE_EXPORT_GOLDEN=1 cargo test -p padada-core --test export_golden -- --nocapture`
  （只在确认导出行为有意变化后执行，并说明原因）。
- 文字固定使用 `epaint_default_fonts::HACK_REGULAR`（MIT / Bitstream Vera，随 Cargo 依赖提供，
  不把字体文件入库），保证跨平台栅格结果一致。
