fn the_cable_snaps(me, who) {
    object("Torn cable").burst();
}

fn the_pipe_leaks(me, who) {
    object("Leak in the pipe").switch_on();
    after(5, "the_pipe_is_empty");
}

fn the_pipe_is_empty(me, who) {
    object("Leak in the pipe").switch_off();
}
