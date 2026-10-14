<?php
declare(strict_types=1);
require __DIR__.'/.runinator-sdk/php/Runinator.php';
$registry=new Runinator\Registry();
$registry->register('greet',function(Runinator\JsonRecord $input,Runinator\Context $context): object {
 $context->message('Preparing greeting');
 return (object)['message'=>'Hello '.$input->string('name')];
});
$registry->run();
