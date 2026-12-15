<?php

namespace PestBareTest;

use PHPUnit\Framework\TestCase;

abstract class Base extends TestCase
{
    public function check(): void {}
}

uses(Base::class);

test('proxy', function (): void {
    test()->check();
    test()->missing();
});

function helper(): void
{
    test()->check();
    test()->other();
}

test()->outside();
