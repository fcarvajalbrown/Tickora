fn darkness(me, who) {
    object("Ceiling lamp").put_out();
    after(4, "it_wakes");
}

fn it_wakes(me, who) {
    object("Sleeper").wake();
}

fn fill_the_lamp(me, who) {
    if object("Ceiling lamp").is_lit {
        say("The lamp burns already.");
        return;
    }
    object("Ceiling lamp").light();
    take_away("oil_flask", 1);
    give("empty_flask", 1);
}
