<?php

namespace PunMixinVisibility;

class Inner
{
    /** @var list<int> */
    protected array $hidden = [];

    public int $shown = 1;
}

/** @mixin Inner */
trait Mixes
{
}

class Outer
{
    use Mixes;

    public function __get(string $name): mixed
    {
        return null;
    }
}

/** @mixin Inner */
class Direct
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

function read(Outer $outer, Direct $direct): void
{
    \PHPStan\dumpType($outer->hidden);
    \PHPStan\dumpType($direct->hidden);
    \PHPStan\dumpType($direct->shown);
}
