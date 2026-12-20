use thumbos::desk;
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.is_empty() {
        println!("{}", desk::HELP);
        return;
    }
    match desk::execute(&mut "/".into(), &args) {
        Ok(s) => {
            if !s.is_empty() {
                println!("{s}")
            }
        }
        Err(e) => {
            eprintln!("shoji: {e}");
            std::process::exit(1)
        }
    }
}
