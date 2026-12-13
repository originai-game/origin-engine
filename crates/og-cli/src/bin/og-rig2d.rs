const HELP: &str = "Usage: og-rig2d PROJECT MODULE/RIG --in-place (backs up the original declaration under sources/)";

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [flag] if flag == "--help" || flag == "-h" => {
            println!("{HELP}");
            Ok(())
        }
        [root, id, flag] if flag == "--in-place" => {
            for file in og_cook::cook::export_rig2d(std::path::Path::new(root), id)? {
                println!("{file}");
            }
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}
