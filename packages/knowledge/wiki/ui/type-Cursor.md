<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-Cursor"></a>

### `Cursor` (enum)

The pointer's shape over an element (CSS cursor's keywords, CSS UI 4 §5.1, docs/ui.md §2), inherited by its subtree.

A string: one of the variants below. The zero value is `"auto"`.

| Variant | Doc |
|---|---|
| `"auto"` | Its parent's; with none set above it, a text control's I-beam, a draggable element's open hand (closed while dragged), a link's hand, else the arrow. |
| `"default"` | The arrow. |
| `"pointer"` | The hand (a link). |
| `"text"` | The I-beam. |
| `"grab"` | An open hand. |
| `"grabbing"` | A closed hand. |
| `"move"` | The move arrows. |
| `"notAllowed"` | The slashed circle. |
| `"crosshair"` | The crosshair. |
| `"help"` | The question mark. |
| `"wait"` | Busy. |
| `"progress"` | Busy, still taking input. |
| `"resizeEw"` | Left and right. |
| `"resizeNs"` | Up and down. |
| `"resizeNesw"` | Up right and down left. |
| `"resizeNwse"` | Up left and down right. |
| `"zoomIn"` | The magnifier with a plus. |
| `"zoomOut"` | The magnifier with a minus. |
| `"none"` | Hidden (a game drawing its own). |
| `"contextMenu"` | A menu is available. |
| `"cell"` | A cell or cells can be selected. |
| `"verticalText"` | The I-beam of vertical text. |
| `"alias"` | An alias or shortcut is made. |
| `"copy"` | A copy is made. |
| `"noDrop"` | It cannot be dropped here. |
| `"allScroll"` | Scrolls in any direction. |
| `"resizeCol"` | A column resizes left and right. |
| `"resizeRow"` | A row resizes up and down. |
| `"resizeN"` | Its top edge moves. |
| `"resizeE"` | Its right edge moves. |
| `"resizeS"` | Its bottom edge moves. |
| `"resizeW"` | Its left edge moves. |
| `"resizeNe"` | Its top right corner moves. |
| `"resizeNw"` | Its top left corner moves. |
| `"resizeSe"` | Its bottom right corner moves. |
| `"resizeSw"` | Its bottom left corner moves. |

```rust
/// The pointer's shape over an element (CSS cursor's keywords, CSS UI 4 §5.1, docs/ui.md §2), inherited by its subtree.
pub enum Cursor {
    /// Its parent's; with none set above it, a text control's I-beam, a draggable element's open hand (closed while dragged), a link's hand, else the arrow.
    auto,
    /// The arrow.
    default,
    /// The hand (a link).
    pointer,
    /// The I-beam.
    text,
    /// An open hand.
    grab,
    /// A closed hand.
    grabbing,
    /// The move arrows.
    r#move,
    /// The slashed circle.
    notAllowed,
    /// The crosshair.
    crosshair,
    /// The question mark.
    help,
    /// Busy.
    wait,
    /// Busy, still taking input.
    progress,
    /// Left and right.
    resizeEw,
    /// Up and down.
    resizeNs,
    /// Up right and down left.
    resizeNesw,
    /// Up left and down right.
    resizeNwse,
    /// The magnifier with a plus.
    zoomIn,
    /// The magnifier with a minus.
    zoomOut,
    /// Hidden (a game drawing its own).
    none,
    /// A menu is available.
    contextMenu,
    /// A cell or cells can be selected.
    cell,
    /// The I-beam of vertical text.
    verticalText,
    /// An alias or shortcut is made.
    alias,
    /// A copy is made.
    copy,
    /// It cannot be dropped here.
    noDrop,
    /// Scrolls in any direction.
    allScroll,
    /// A column resizes left and right.
    resizeCol,
    /// A row resizes up and down.
    resizeRow,
    /// Its top edge moves.
    resizeN,
    /// Its right edge moves.
    resizeE,
    /// Its bottom edge moves.
    resizeS,
    /// Its left edge moves.
    resizeW,
    /// Its top right corner moves.
    resizeNe,
    /// Its top left corner moves.
    resizeNw,
    /// Its bottom right corner moves.
    resizeSe,
    /// Its bottom left corner moves.
    resizeSw,
}
```

<sub>Module `ui` line 468</sub>
