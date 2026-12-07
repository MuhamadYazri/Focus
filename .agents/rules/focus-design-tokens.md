# Focus-Native Design Tokens & Brand Rule

Apply these exact brand tokens across all Focus-Native Desktop (`desktop-tauri/`, `desktop-rust/`) and design (`desktop_ui_design.figcraft`) work:

## 1. Monochrome Neutral Ramp (`R == G == B` Only)
- **Dark:** Canvas `#0F0F0F`, Surface `#161616`, Elevated `#212121`, Hairline `#262626`, Primary Ink `#F5F5F5`, Muted `#8A8A8A`, Clock Min `#8E8E8E`, Clock Sec `#F5F5F5`.
- **Light (closer = brighter):** Canvas `#F4F4F4`, Surface `#FFFFFF`, Elevated `#EBEBEB`, Hairline `#E4E4E4`, Primary Ink `#111111`, Muted `#6B6B6B`, Clock Min `#8F908C`, Clock Sec `#050505`.
- **Accents (Restrained):** Brand/Active Focus `#F97316`, Positive `#10B981`, Destructive `#EF4444`.
- **Editorial Category Pigments:** `#171513`, `#C86D1E`/`#E89242`, `#2D6A4F`/`#4CA976`, `#B84A32`/`#E06A50`, `#2B5B84`/`#5890C4`, `#6C466E`/`#A478A6`, `#7A5C38`/`#B58E67`, `#6E6A63`.

## 2. Typography & Signature Clock
- **Interface Font:** `Inter` (`400` Regular, `500` Medium, `600` SemiBold rare). Desktop body/inputs/rows `14px`, card titles `15px`, secondary `13px`, meta `12px` minimum, KPI figures `30px` (`tabular-nums`).
- **Display Clock Font:** `Clash Display` Bold (`public/fonts/clash_display_*.ttf`).
- **Signature Timer Detail:** Stacked `min` (bottom ~30% cropped, muted stone) over `sec` (full height, crisp ink) framed by 1px hairlines, with overlapping tens-in-front `8px` canvas-bg knockout stroke (`.digit-knockout-stroke`) and adjacent vertical cycle drum (`01 / 02/04 / 03`).

## 3. Geometry & Viewport Targets
- **Window:** Default `1060×740`–`1120×740`, minimum `820×600` (zero horizontal scrollbars).
- **Concentric Radii:** Window `16px` → Card `14–16px` → Input/Row `10–12px` → Button `8px` → Heatmap cell `3–4px`.
- **Icons:** `lucide-react`, `16px` (`h-4 w-4`), `strokeWidth={1.6}`.
