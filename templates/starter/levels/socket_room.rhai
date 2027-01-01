fn opens_the_gate(me, who) {
    object("Gate").unlock();
    object("Gate").open();
}

fn shuts_the_gate(me, who) {
    object("Gate").shut();
    object("Gate").lock();
}

fn darkens_the_room(me, who) {
    object("Lamp of the room").put_out();
}

fn lights_the_room(me, who) {
    object("Lamp of the room").light();
}

fn gives_the_button_power(me, who) {
    set("button_has_power", true);
}

fn takes_its_power(me, who) {
    set("button_has_power", false);
    object("Lamp behind the gate").put_out();
}

fn presses_the_button(me, who) {
    if get("button_has_power", false) {
        object("Lamp behind the gate").light();
    } else {
        say("Nothing happens. A fuse is missing.");
    }
}
