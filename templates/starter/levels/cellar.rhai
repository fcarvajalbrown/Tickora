fn what_to_do(me, who) {
    say("Get out through the hatch.");
    after(4, "what_to_fear");
}

fn what_to_fear(me, who) {
    say("It can hear you.");
}
