use strict;
use warnings;
use IO::Handle;
use POSIX ();

my $ask_size = $^O eq 'linux' ? 0x5413 : 0x5401;
my $size_changed = 28;
open(my $log, '>>', $ARGV[0]) or die "the log cannot be written: $!";
$log->autoflush(1);
STDOUT->autoflush(1);

sub size {
    my $answer = pack('S4', 0, 0, 0, 0);
    ioctl(STDIN, $ask_size, $answer) or return 'unknown';
    my ($lines, $columns) = unpack('S4', $answer);
    return "${columns}x$lines";
}

my $neighbour = $ARGV[1] // 'none';
my $parent = $$;
if ($neighbour ne 'none' && !fork()) {
    $SIG{WINCH} = 'IGNORE';
    while (getppid() == $parent) {
        size() if $neighbour eq 'asks';
    }
    exit;
}
my $heard = sub { syswrite($log, 'signal ' . size() . "\n") };
my $at_once = POSIX::SigAction->new($heard, POSIX::SigSet->new());
POSIX::sigaction($size_changed, $at_once) or die "no signals: $!";
system('stty', 'raw', '-echo');
print "ready\r\n";
while (1) {
    my $read = sysread(STDIN, my $key, 1);
    syswrite($log, 'key ' . size() . "\n") if $read;
    last if defined $read && !$read;
}
