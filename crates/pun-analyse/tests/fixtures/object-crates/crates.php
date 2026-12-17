<?php

namespace PunObjectCrates;

final class Bag
{
}

class Base
{
}

class Sub extends Base
{
}

function reads(Bag $bag, Sub $sub): void
{
    $bag->items->count();
    $bag->total += 1;
    $sub->name->trim();
    $bag->seen = true;
    if ($bag->seen) {
        $bag->other->call();
    }
}
