fn it_notices(me, who) {
    object("Bundle").play_2();
}

fn it_gets_dark(me, who) {
    object("Room lamp").put_out();
}

fn it_calms_down(me, who) {
    object("Bundle").play();
    object("Room lamp").light();
}
