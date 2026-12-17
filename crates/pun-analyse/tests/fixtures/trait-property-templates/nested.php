<?php

declare(strict_types=1);

namespace TraitPropertyTemplatesNested;

final class Apple {}

final class Pear {}

/**
 * @template TRow of object
 */
trait HoldsRows
{
    /** @var array{TRow|null, TRow}|null */
    private ?array $rows = null;
}

/**
 * @template TItem of object
 */
trait HoldsItems
{
    /** @use HoldsRows<TItem> */
    use HoldsRows;
}

trait HoldsApples
{
    /** @use HoldsItems<Apple> */
    use HoldsItems;
}

final class Basket
{
    use HoldsApples;

    public function apples(Apple $apple): void
    {
        $this->rows = [null, $apple];
    }

    public function pears(Pear $pear): void
    {
        $this->rows = [null, $pear];
    }
}

final class Crate
{
    /** @use HoldsItems<Pear> */
    use HoldsItems;

    public function apples(Apple $apple): void
    {
        $this->rows = [null, $apple];
    }

    public function pears(Pear $pear): void
    {
        $this->rows = [$pear, $pear];
    }
}
