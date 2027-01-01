fn lets_the_tub_go(me, who) {
    object("Tub cart").release();
}

fn holds_the_tub(me, who) {
    object("Tub cart").brake();
}

fn sets_the_switch(me, who) {
    object("Switch").set_aside();
}

fn sets_it_back(me, who) {
    object("Switch").set_straight();
}

fn sends_the_flat_cart(me, who) {
    object("Flat cart").shove_ahead();
}

fn drops_the_crate(me, who) {
    object("Chain").drop();
    object("What the noise wakes").wake();
}
