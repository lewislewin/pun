<?php

namespace PestTraits;

use PHPUnit\Framework\TestCase;

abstract class Base extends TestCase
{
    protected function prepare(): void {}
}

trait Helper
{
    protected function fluent(): static
    {
        return $this;
    }

    private function secret(): int
    {
        return 1;
    }
}

trait Users
{
    protected function label(): string
    {
        return 'name';
    }
}

trait Inner
{
    protected function deep(): int
    {
        return 1;
    }
}

trait Outer
{
    use Inner;
}

uses(Base::class, Helper::class, Users::class, Outer::class);

test('bound', function (): void {
    \PHPStan\dumpType($this);
    \PHPStan\dumpType($this->label());
    \PHPStan\dumpType($this->fluent());
    $this->fluent()->label();
    $this->secret();
    $this->prepare();
    $this->nothing();
    \PHPStan\dumpType($this->deep());
    $this
        ->fluent()
        ->label();
});

function helper(): void
{
    \PHPStan\dumpType(test());
    test()->prepare();
    test()->label();
    test()->fluent()->label();
}
