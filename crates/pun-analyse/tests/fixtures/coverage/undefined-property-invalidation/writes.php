<?php

namespace UndefinedPropertyInvalidation;

class Base
{
    /** @return $this */
    public function inherited()
    {
        return $this;
    }
}

class Target extends Base
{
    public function void(): void
    {
    }

    public function same(): static
    {
        return $this;
    }

    /** @return $this */
    public function fluent()
    {
        return $this;
    }

    /** @phpstan-impure */
    public function impure(): int
    {
        return 1;
    }

    public function pure(): int
    {
        return 1;
    }

    public function self(): self
    {
        return $this;
    }

    /** @return void */
    public function documentedVoid()
    {
    }

    public function inherited(): static
    {
        return $this;
    }

    public function own(): void
    {
        $this->c1 = 1;
        $this->documentedVoid();
        echo $this->c1;
        if (isset($this->c2)) {
            $this->void();
            echo $this->c2;
        }
        $this->c3 = 1;
        $this->pure();
        echo $this->c3;
    }
}

function writes(Target $o): void
{
    $o->b1 = 1;
    $o->void();
    echo $o->b1;
    $o->b2 = 1;
    $o->same();
    echo $o->b2;
    $o->b3 = 1;
    $o->fluent();
    echo $o->b3;
    $o->b4 = 1;
    $o->impure();
    echo $o->b4;
    $o->b5 = 1;
    $o->pure();
    echo $o->b5;
    $o->b6 = 1;
    $o->self();
    echo $o->b6;
    $o->b7 = 1;
    $o->inherited();
    echo $o->b7;
    $o->b8 = 1;
    $o->missing();
    echo $o->b8;
    if (isset($o->b9)) {
        $o->void();
        echo $o->b9;
    }
}
