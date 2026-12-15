<?php

namespace StubMagicProperties;

function read(Bag $bag, Plain $plain): void
{
    \PHPStan\dumpType($bag->kept);
    echo $bag->dropped;
    \PHPStan\dumpType($plain->own);
}
