# ew_gis_test

`ew_gis_test` is the package-level public-API test bench for `ew_gis`.

It is intentionally UI-independent: the desktop `ewfuse` window is only a thin
GPUI adapter over this crate. CI and standalone users can run the same cases
without a window server.

## Layout

```text
src/
  lib.rs              public entry points + package smoke tests
  harness.rs          Case / Category / Settings / Run / SuiteReport / run_*
  forms.rs            ElementPage / FieldSpec / FormState + 12 detailed pages
  fixtures.rs         document builders, styles, geometry and shared helpers
  suites/
    app.rs            Config 默认值 + SceneMode
    point.rs          PointElement + document lifecycle
    line.rs           LineElement
    area.rs           AreaElement
    rectangle.rs      RectangleElement
    ellipse.rs        EllipseElement
    arrow.rs          ArrowElement
    arc.rs            ArcElement
    curve.rs          CurveElement
    sector.rs         SectorElement
    search_area.rs    SearchAreaElement
    label.rs          LabelElement / LabelSpec
    icon.rs           IconElement
    document.rs       selection, layers, groups, history, clear
    style.rs          FillStyle / DashStyle / CommonStyle
    geometry.rs       PlotGeometry + element bounds
    menu.rs           MenuRegistry / providers / PlotCommandRegistry
    math.rs           geo, camera, tile address
    tiles.rs          XYZ/TMS/ArcGIS/WMS + procedural tiles
    data.rs           GeoJSON import/export
    events.rs         ViewerEvent values
    performance.rs    batch insert/style/translate/geometry
    viewer.rs         GPU Viewer lifecycle and frames
    screenshot.rs     FrameRgba + PNG
    gpu.rs            headless GpuContext
  bin/ew_gis_test.rs  CI runner and --list
```

Each `Case` carries:

- stable id (`point.create`);
- `Category` (UI tab);
- list of public API paths exercised (`apis`);
- a function `fn(&Settings) -> CaseResult`.

`CaseResult` is a list of named checks with pass/fail and optional detail.
`run_case` catches panics, so one bad case cannot hide the rest.

## Element test pages

`forms.rs` defines one `ElementPage` for every plotting element. Every page has
four sections:

- `几何 / 元素参数`: all geometry/parameter setters for that element.
- `样式`: enabled/visible/order, fill RGBA/pattern, stroke RGBA/width, dash.
- `批量设置`: count, seed, row/grid/random layout, spacing, jitter, batch style.
- `测试选项`: high-detail and per-check switches.

The desktop window generates its forms from these pages. `FormState` is the
single source of truth for both CLI runs and the GPUI widgets:

```text
FormState -> Settings -> run_category(page.category, settings)
```

Every field key is documented by `FieldSpec::key`; the UI shows both the label
and the key so a result can be traced back to the form.

## Live EW GIS preview

Every element-page run builds a preview scene with `preview::preview_elements`
and broadcasts it to every open integrated EW GIS panel. Preview elements are
placed on a dedicated `EW GIS Tests` layer, so runs accumulate across clicks.
The test lab's **清除全部测试内容** button clears only that layer; user and demo
plots are left untouched.

## Run

```text
cargo test -p ew_gis_test
cargo run -p ew_gis_test -- --list
cargo run -p ew_gis_test
cargo run -p ew_gis_test -- --category point
cargo run -p ew_gis_test -- --pages
cargo run -p ew_gis_test -- --category 点 --form 点 --set shape=2 --set count=3
```

## Desktop window

`ewfuse` opens the package through `Help > EW GIS Test` (or
`ZED_EW_GIS_TEST_OPEN=1`). It maps every `Category` to a tab and calls
`run_category`; it does not contain its own test logic.

## Coverage policy

A case is registered only when it exercises a real public API path, not a
private helper. The `apis` field is the review artifact: adding a public API
should add a case and its paths. The current registry contains 40 cases across 26 categories, covering the element types,
document/selection/layer/history surfaces, styles, geometry, menu core, math,
tiles, data import/export, events, performance, GPU/viewer and screenshot/PNG.
Run `cargo run -p ew_gis_test -- --list` for the exact inventory.
