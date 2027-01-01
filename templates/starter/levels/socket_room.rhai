fn opens_the_gate(me, who) {
    object("Gate").unlock();
    object("Gate").open();
}

fn shuts_the_gate(me, who) {
    object("Gate").shut();
    object("Gate").lock();
}
