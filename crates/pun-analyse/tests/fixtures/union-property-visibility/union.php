<?php

namespace UnionPropertyVisibility;

class Items
{
    /** @var list<int> */
    protected array $items = [];
}

/**
 * @property list<int> $items
 */
final class Tagged extends Items
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

/**
 * @property list<int> $items
 */
final class Model
{
    public function __get(string $name): mixed
    {
        return null;
    }
}

final class Plain extends Items {}

function read(Model|Plain $either, Tagged $tagged, Model|Tagged $both): void
{
    echo count($either->items);
    echo count($tagged->items);
    echo count($both->items);
}
