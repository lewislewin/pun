<?php

namespace PunInheritedModelAnnotations;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;

use function PHPStan\Testing\assertType;

/**
 * @method static Builder|Item query()
 * @method static Builder|Item newModelQuery()
 * @method static Builder|Item popular()
 * @method static Builder|Item named(string $name)
 */
class Item extends Model
{
    /**
     * @param Builder<Item> $query
     * @return Builder<Item>
     */
    public function scopeNamed(Builder $query, string $name): Builder
    {
        return $query->where('name', $name);
    }
}

class Child extends Item
{
}

function test(Item $item, Child $child): void
{
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', Item::query());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', Item::named('a'));
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Child>', Child::query());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Child>', Child::newModelQuery());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', Child::popular());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Child>', Child::named('a'));
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', $child->query());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', $child->newModelQuery());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Child>', $child->newQuery());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Child>', $child->named('a'));
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', $child->popular());
    assertType('Illuminate\Database\Eloquent\Builder<PunInheritedModelAnnotations\Item>', $item->newModelQuery());
}
