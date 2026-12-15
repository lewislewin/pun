<?php

namespace EnumKey;

enum Option: string
{
    case A = 'a';
}

class C
{
    /**
     * @return array<Option, string|null>
     */
    public function f(bool $again): array
    {
        if ($again) {
            return $this->f(false);
        }
        \PHPStan\dumpType($this->f(true));

        return [Option::A, null];
    }

    /**
     * @param array<\stdClass|int, string> $objects
     * @param array<array<int>, string> $arrays
     */
    public function g(array $objects, array $arrays): void
    {
        \PHPStan\dumpType($objects);
        \PHPStan\dumpType($arrays);
    }
}
