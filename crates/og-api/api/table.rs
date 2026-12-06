//! A game's data as rows keyed by id: items, abilities, recipes, loot, waves, levels. Author file.table in content/**/*.ts against a component declared in project.schemas. Cook validates rows and references and packs native reflected values. load installs these rows; replace installs generated runtime values. Stable handles survive reordering, reload and saves. The values are the game's: nothing here picks, sums or balances them.
#![og::module(table, core(TableRow, load, row, rows, get))]

/// A row of a loaded table: a hash of its table's asset id and its own id (52 bits, so exact as a number), never 0. It names the same row after a reload or in a save; a row a table no longer has answers no values (og.table.missing lists who still holds one).
#[og::handle]
pub struct TableRow;

/// A stable row handle. Author {row: 'id'} for this table or {table: ref('module/table'), row: 'id'} for another table.
#[og::column(array = Uint32Array, stride = 2, value = TableRow)]
pub struct TableRow;

/// A loaded table.
pub struct TableInfo {
    /// Its asset id, which og.table.row and og.table.rows take.
    pub path: String,
    /// The component its rows are read as.
    pub schema: String,
    /// The language of its `text` fields' base text.
    pub locale: String,
    /// Its row ids, in file order.
    pub rows: List<String>,
}

/// Which row a handle names.
pub struct TableRowName {
    /// The table's asset id.
    pub table: String,
    /// The row's id.
    pub id: String,
    /// The component its table was loaded as, which og.table.get takes.
    pub schema: String,
}

/// A field that holds a TableRow handle no loaded table has (og.table.missing): a row deleted since a save, or a table not loaded yet.
pub struct MissingRow {
    /// The entity whose component holds it; null for a resource.
    pub entity: Entity,
    /// The component or resource.
    pub record: String,
    /// The field.
    pub field: String,
    /// The handle it holds.
    pub row: TableRow,
}

/// Read a cooked table as `schema`'s rows: each field of a row is checked against the component's field of that name (its kind, a str's capacity, an enum's variants, a list's length), a field left out takes its default, and a row field holds a TableRow. All or nothing: a table with one bad field is refused, and one loaded before stays as it was. Loading a path again replaces its rows; handles stay valid for the ids it still has. Its `text` fields' base text joins og.i18n. Load tables in setup: a hot reload runs setup again.
#[og::aliases(
    "data table, item database, spreadsheet, ScriptableObject, DataTable, CSV rows, game data, load items, json data"
)]
#[og::returns(
    "Refused for a path that is not a cooked table, a different or undeclared component, colliding row handles, or incompatible values."
)]
pub fn load<C: AnyComponent>(
    /// The world.
    world: World,
    /// The table's path.
    path: String,
    /// The game component each row is read as.
    schema: C,
) -> Result<TableInfo> {
}

/// Atomically replace a table with structured runtime rows. Values use the component's runtime shapes and numeric asset/row handles, not author ref tokens. Omitted fields take their component defaults. Refusal preserves the previous table. Author files go through file.table and cook instead.
#[og::returns("Refused as og.table.load is.")]
pub fn replace<C: AnyComponent>(
    /// The world.
    world: World,
    /// The canonical identity to install, such as base/items.
    path: String,
    /// {locale?: string, strings?: {[key: string]: string}, rows: [{id: string, values: {...}}]}; row IDs must be unique and nonempty; strings supplies localized base messages.
    data: WireValue,
    /// The game component each row is read as.
    schema: C,
) -> Result<TableInfo> {
}

/// The handle of a row by its table and id.
#[og::returns("Refused for a table not loaded or an id it lacks.")]
pub fn row(
    /// The world.
    world: World,
    /// The table's path.
    table: String,
    /// The row's id.
    id: String,
) -> Result<TableRow> {
}

/// Every row of a loaded table, in file order.
#[og::returns("Refused for a table not loaded.")]
pub fn rows(
    /// The world.
    world: World,
    /// The table's path.
    table: String,
) -> Result<List<TableRow>> {
}

/// A row's values, as the component its table was loaded as.
#[og::returns("Refused for a row no loaded table has, or a table loaded as another component.")]
pub fn get<C: AnyComponent>(
    /// The world.
    world: World,
    /// The row.
    row: TableRow,
    /// The component its table was loaded as.
    schema: C,
) -> Result<Value<C>> {
}

/// Which table and id a row's handle names.
#[og::returns("Refused for a row no loaded table has.")]
pub fn name(
    /// The world.
    world: World,
    /// The row.
    row: TableRow,
) -> Result<TableRowName> {
}

/// Every component and resource field holding a TableRow that no loaded table has, by entity then record and field: what a save from before a row was deleted still refers to. Ask after og.WorldRestored.
#[og::returns("Empty when every row held is loaded.")]
pub fn missing(
    /// The world.
    world: World,
) -> List<MissingRow> {
}
