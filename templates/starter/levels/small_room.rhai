fn darkness(me, who) {
    object("Ceiling lamp").put_out();
    after(4, "it_wakes");
}

fn it_wakes(me, who) {
    object("Sleeper").wake();
}
