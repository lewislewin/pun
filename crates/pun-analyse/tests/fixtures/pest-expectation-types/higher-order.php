<?php

namespace PestHigherOrder;

final class Item
{
    public function key(): int
    {
        return 1;
    }

    public function touch(): void {}
}

final class Items
{
    public function __construct(private ?Item $item) {}

    public function first(): ?Item
    {
        return $this->item;
    }
}

function higherOrder(Items $items, ?Item $maybe): void
{
    \PHPStan\dumpType(expect($items)->first());
    \PHPStan\dumpType(expect($items)->first()->toBe(null));
    \PHPStan\dumpType(expect($items)->first()->key());
    \PHPStan\dumpType(expect($maybe)->key());
    \PHPStan\dumpType(expect(new Item())->touch());
    \PHPStan\dumpType(expect($items)->first()->and($maybe));
    expect($items)->missing();
}
