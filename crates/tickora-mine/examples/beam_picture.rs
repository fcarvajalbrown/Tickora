fn main() -> Result<(), String> {
    let file = std::env::args().nth(1).ok_or("beam_picture FILE")?;
    let picture = tickora_mine::gobo::image().to_png()?;
    std::fs::write(&file, picture).map_err(|error| format!("{file}: {error}"))
}
