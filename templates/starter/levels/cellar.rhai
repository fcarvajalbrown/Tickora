fn what_to_do(me, who) {
    say("Get out through the hatch.");
    after(4, "what_to_fear");
}

fn what_to_fear(me, who) {
    say("It can hear you.");
}

fn the_lamp_fails(me, who) {
    after(1.5, "the_lamp_goes_out");
}

fn the_lamp_goes_out(me, who) {
    object("Lamp by the oil").put_out();
}
