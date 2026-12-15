<?php

namespace AssignUnion;

class Opt
{
}

class A
{
    public mixed $o = null;
}

class B
{
}

class M
{
    public function __get(string $name): mixed
    {
        return null;
    }

    public function __set(string $name, mixed $value): void
    {
    }
}

function f(A|B|null $x): void
{
    $x->o = new Opt();
    \PHPStan\dumpType($x->o);
}

function g(A|null $x): void
{
    $x->o = new Opt();
    \PHPStan\dumpType($x->o);
}

function h(M|A $x): void
{
    $x->o = new Opt();
    \PHPStan\dumpType($x->o);
}

final class F
{
}

interface I
{
}

function k(B $x): void
{
    $x->o = new Opt();
    \PHPStan\dumpType($x->o);
}

function l(F $x): void
{
    $x->o = new Opt();
    \PHPStan\dumpType($x->o);
}

function m(I $x, $y, object $z): void
{
    $x->o = new Opt();
    \PHPStan\dumpType($x->o);
    $y->o = new Opt();
    \PHPStan\dumpType($y->o);
    $z->o = new Opt();
    \PHPStan\dumpType($z->o);
}
