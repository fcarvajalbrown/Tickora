fn count_the_shelf(me, who) {
    let weight = 0;
    for number in 1..=count_rows("shelf") {
        let thing = row_at("shelf", number);
        if cell("shelf", thing, "wanted") {
            weight += cell("shelf", thing, "count") * cell("shelf", thing, "weight");
        }
    }
    set("weight", weight);
    if weight == cell("shelf", "lantern", "weight") + 2.25 {
        level().win();
    }
}
