<?php

declare(strict_types=1);

namespace PunAccessorWrite;

use Illuminate\Database\Eloquent\Casts\Attribute;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

final class Price
{
}

/**
 * @property Price $total
 * @property Price $amount
 * @property Price $label
 */
class Ticket extends Model
{
    /**
     * @param mixed $value
     */
    public function getTotalAttribute($value) // @phpstan-ignore missingType.return
    {
        return new Price();
    }

    /**
     * @param mixed $value
     */
    public function setTotalAttribute($value): void
    {
        $this->attributes['total'] = $value;
    }

    /**
     * @param mixed $value
     */
    public function getAmountAttribute($value): Price
    {
        return new Price();
    }

    /**
     * @param mixed $value
     */
    public function getCountAttribute($value): Price
    {
        return new Price();
    }

    /**
     * @return Attribute<string, int>
     */
    protected function label(): Attribute
    {
        return Attribute::make(get: fn (): string => 'label', set: fn (int $value): int => $value);
    }
}

final class Order extends Ticket
{
}

/**
 * @property mixed $replaced
 * @property Price $replaced
 * @property int $narrowed
 * @property-read string $narrowed
 * @phpstan-property Price $vendored
 * @property int $vendored
 */
final class Bag
{
    public function __get(string $name): mixed
    {
        return null;
    }

    public function __set(string $name, mixed $value): void
    {
    }
}

function write(Ticket $ticket, Order $order, Bag $bag): void
{
    assertType('mixed', $ticket->total);
    assertType('string', $bag->narrowed);
    assertType('PunAccessorWrite\Price', $bag->vendored);
    $ticket->total = 1;
    $ticket->amount = 1;
    $order->amount = 1;
    $ticket->count = 1;
    $ticket->label = 'label';
    $ticket->label = 1;
    $bag->replaced = 1;
    $bag->narrowed = 'narrowed';
    $bag->vendored = 1;
}
