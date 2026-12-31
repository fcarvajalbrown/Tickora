use strict;
use warnings;
use integer;
use Compress::Zlib;

my ($file) = @ARGV or die "name the PNG to write\n";
my $side = 256;

sub chance {
    my ($x, $y, $salt) = @_;
    my $bits = ($x * 374761393 + $y * 668265263 + $salt * 1442695041) & 0xffffffff;
    $bits = (($bits ^ ($bits >> 13)) * 1274126177) & 0xffffffff;
    return ($bits ^ ($bits >> 16)) & 0xffff;
}

sub cloud {
    no integer;
    my ($x, $y, $cells, $salt) = @_;
    my ($across, $down) = ($x * $cells / $side, $y * $cells / $side);
    my ($column, $row) = (int($across), int($down));
    my ($right, $under) = ($across - $column, $down - $row);
    $_ = $_ * $_ * (3 - 2 * $_) for $right, $under;
    my $at = sub { chance(($column + $_[0]) % $cells, ($row + $_[1]) % $cells, $salt) / 65535 };
    my $high = $at->(0, 0) * (1 - $right) + $at->(1, 0) * $right;
    my $low = $at->(0, 1) * (1 - $right) + $at->(1, 1) * $right;
    return $high * (1 - $under) + $low * $under;
}

sub held {
    no integer;
    my ($share) = @_;
    return $share < 0 ? 0 : $share > 1 ? 1 : $share;
}

sub pixel {
    no integer;
    my ($x, $y) = @_;
    my ($across, $down) = (($x + 0.5) / $side, ($y + 0.5) / $side);
    my ($edge) = sort { $a <=> $b } $across, 1 - $across, $down, 1 - $down;
    my $rot = 0.3 * cloud($x, $y, 7, 1) + 0.35 * cloud($x, $y, 29, 2) + 0.35 * cloud($x, $y, 85, 3);
    my $spots = held(($rot + held(1 - $edge * 9) * 0.36 - 0.72) * 6);
    my $wiped = 0.5 * cloud($x + $y / 2, $y, 5, 4) + 0.5 * cloud($x * 3 + $y, $y / 3, 48, 5);
    my $haze = 0.05 + held($wiped - 0.42) * 0.35;
    my $cover = held($spots * 0.94 + $haze * (1 - $spots));
    my $shade = $spots * 0.94 / $cover;
    my @haze = (132, 126, 112);
    my @spot = (34, 27, 20);
    my @color = map { int($haze[$_] * (1 - $shade) + $spot[$_] * $shade + 0.5) } 0 .. 2;
    return pack 'C4', @color, int($cover * 255 + 0.5);
}

sub chunk {
    my ($name, $body) = @_;
    return pack('N', length $body) . $name . $body . pack('N', crc32($name . $body));
}

my $rows = '';
for my $y (0 .. $side - 1) {
    $rows .= "\0" . join '', map { pixel($_, $y) } 0 .. $side - 1;
}
open my $out, '>:raw', $file or die "$file: $!\n";
print $out "\x89PNG\r\n\x1a\n";
print $out chunk('IHDR', pack('NNC5', $side, $side, 8, 6, 0, 0, 0));
print $out chunk('IDAT', compress($rows, 9));
print $out chunk('IEND', '');
close $out;
