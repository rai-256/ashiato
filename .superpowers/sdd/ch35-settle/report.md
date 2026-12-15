# CH35 の処置の fix report（settle が追記する）

## settle（re-review 4 の後）

### R25
- 変更: `crates/collector-windows/src/autostart.rs` の試験 mod で、`schtasks_is_pinned_to_system32_not_searched_on_path` と `st54_entry_name_uses_channel` の間にあった `use std::path::Path;` を mod の先頭（`use super::*;` の直後）へ移した。動作は変えない。
- 走らせたもの: `scripts/quiet-run unit -- cargo test -p ashiato-collector-windows --lib autostart` → rc=0、`10 passed; 0 failed`（schtasks_is_pinned_to_system32_not_searched_on_path を含む）。`cargo fmt -p ashiato-collector-windows -- --check` → 差分なし。
