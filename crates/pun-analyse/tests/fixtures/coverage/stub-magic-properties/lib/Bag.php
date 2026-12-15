<?php

namespace StubMagicProperties;

/**
 * @property-read int $kept
 * @property-read string $dropped
 */
class Bag
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

/**
 * @property-read int $own
 */
class Plain
{
    public function __get(string $name): mixed
    {
        return null;
    }
}
