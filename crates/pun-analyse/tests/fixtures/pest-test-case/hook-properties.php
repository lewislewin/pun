<?php

namespace PunHookProperties;

class Base
{
    public function base(): void {}
}

class Child extends Base
{
    public function child(): void {}
}

describe('child', function (): void {
    beforeEach(function (): void {
        $this->thing = new Child();
        \PHPStan\dumpType($this->thing);
    });

    it('reads both hooks', function (): void {
        \PHPStan\dumpType($this->thing);
        $this->thing->child();
    });
});

describe('base', function (): void {
    beforeEach(function (): void {
        $this->thing = new Base();
    });

    it('reads both hooks too', function (): void {
        $this->thing->base();
    });
});
