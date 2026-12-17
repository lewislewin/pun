<?php

namespace PestBareTestHooks;

use PHPUnit\Framework\TestCase;

abstract class Base extends TestCase {}

final class Thing
{
    public function thing(): void {}
}

uses(Base::class);

beforeEach(function (): void {
    test()->thing = new Thing();
});

test('reads it', function (): void {
    \PHPStan\dumpType($this->thing);
    \PHPStan\dumpType(test()->thing);
});

function helper(): void
{
    test()->thing = null;
    \PHPStan\dumpType(test()->thing);
}
