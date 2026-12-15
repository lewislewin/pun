<?php

namespace PestExpectationTypes;

final class Basket
{
}

function types(string $string, ?string $nullable, mixed $mixed): void
{
    \PHPStan\dumpType(expect($string));
    \PHPStan\dumpType(expect());
    \PHPStan\dumpType(expect($nullable)->toBe('a'));
    \PHPStan\dumpType(expect($nullable)->toBeString());
    \PHPStan\dumpType(expect($mixed)->toBeInstanceOf(Basket::class));
    \PHPStan\dumpType(expect($nullable)->not);
    \PHPStan\dumpType(expect($nullable)->not->toBeNull());
    \PHPStan\dumpType(expect($nullable)->toBeString()->not);
}
