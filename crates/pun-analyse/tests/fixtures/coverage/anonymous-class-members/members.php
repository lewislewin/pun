<?php

declare(strict_types=1);

namespace AnonymousClassMembers;

interface Named
{
    public function name(): string;
}

function takesInt(int $value): void
{
}

function members(): void
{
    $object = new class implements Named {
        public string $label = 'a';

        public function name(): string
        {
            return 'b';
        }

        public function count(): int
        {
            return 1;
        }
    };

    \PHPStan\dumpType($object->label);
    \PHPStan\dumpType($object->name());
    \PHPStan\dumpType($object->count());
    takesInt($object->label);
    takesInt($object->name());
    takesInt($object->count());
    $object->missing;
    $object->missing();
}
