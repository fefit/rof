# rof

ROF is a template engine for Rust that utilizes syntax and data types akin to JavaScript, and incorporates a variety of methods for different data types, offering robust capabilities for template processing.

## Features

1. Condition
   
   ```php
   {%a = 100%}
   {%if($.a > 1 && $.a < 100)%}
    1 < {%a%} < 100
   {%elseif($.a >= 100)%}
    {%a%} >= 100
   {%else%}
     {%a%} <= 1
   {%/if%}
   ```
2. Loop
   ```php
   {%arr = [1, 2, 'test', true]%}
   {%for(item in arr)%}
    item={%item%}
    {%if(item === 'test')%}
      {%continue%}
    {%/if%}
    {%if(item === true)%}
      {%break%}
    {%/if%}
   {%/for%}
   {%obj = {a: 1, b: 2}%}
   {%for((item, key) in obj)%}
    {%key%}:{%item%}
   {%/for%}
   {%for((item, key, index) in obj)%}
    {%index%}-{%key%}:{%item%}
   {%/for%}
   ```

3. Assignment
  
   ```php
   {%a = true%}  
   ```