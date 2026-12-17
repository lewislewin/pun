<?php

namespace InheritedThis;

/** @template T */
class Box {}

class Other {}

trait Hybrid
{
    /**
     * @return Box<$this>
     */
    public function make(bool $other = false)
    {
        return new Box();
    }
}

class Base
{
    use Hybrid;
}

class Child extends Base
{
    /** {@inheritdoc} */
    public function make(bool $other = false)
    {
        if ($other) {
            return new Other();
        }

        return parent::make($other);
    }
}

class Bare extends Base
{
    public function make(bool $other = false)
    {
        if ($other) {
            return new Other();
        }

        return parent::make($other);
    }
}
