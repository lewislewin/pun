<?php

namespace ClassStringTruthiness;

class Offering
{
    /** @return class-string */
    public static function classFor(string $type): string
    {
        return $type;
    }
}

/**
 * @param class-string $class
 * @param class-string<Offering> $offering
 */
function check(string $class, string $offering, string $type): int
{
    if (! $class) {
        return 1;
    }
    if (! $offering) {
        return 2;
    }
    if (! Offering::classFor($type)) {
        return 3;
    }
    if (! Offering::class) {
        return 4;
    }

    return 0;
}
